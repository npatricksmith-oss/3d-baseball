//! What My club's scouts report (league-spec §8), for the player cards, the Scouting screen and
//! the roster. A measured skill is one number. Every other skill, and every potential, is the
//! scouts' best guess with the range the truth lies in. Nothing here is a player's true grade.
use super::stats::measured;
use bb_league::{
    attr::{ATTR_COUNT, Attr},
    develop::climb_end_and_hold,
    offseason::{OffConfig, Office},
    player::{PlayerId, TeamId},
    save::Save,
    scout::{Difficulty, FogConfig, Lens, Reading},
    season::League,
    value::ValueModel,
};
use bb_observe::{Bats, Hand};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The skills that the game uses, for each kind of player.
const HITTING: [Attr; 19] = [
    Attr::BatSpeed,
    Attr::BatControl,
    Attr::Timing,
    Attr::QuickHands,
    Attr::Adjustability,
    Attr::Vision,
    Attr::SpinRecognition,
    Attr::Discipline,
    Attr::Speed,
    Attr::Acceleration,
    Attr::JumpRead,
    Attr::Reaction,
    Attr::Anticipation,
    Attr::ReadSkill,
    Attr::Agility,
    Attr::Hands,
    Attr::ArmStrength,
    Attr::ArmAccuracy,
    Attr::Transfer,
];
const PITCHING: [Attr; 6] = [
    Attr::ArmSpeed,
    Attr::Command,
    Attr::SpinCapacity,
    Attr::Extension,
    Attr::DeliveryTime,
    Attr::Stamina,
];

/// The scouts' best guess and the ends of its range, on the 20 to 80 scale.
type Guess = [f64; 3];

/// Whole grades from 20 to 80. A number alone is exact.
fn shown([center, low, high]: Guess) -> Value {
    let whole = |grade: f64| grade.clamp(20.0, 80.0).round() as u8;
    if low == high {
        json!([whole(center)])
    } else {
        json!([center, low, high].map(whole))
    }
}

/// Can a skill still grow at this age?
fn grows(attr: Attr, age: i32) -> bool {
    climb_end_and_hold(attr).is_some_and(|(end, _)| f64::from(age) < end)
}

/// How good a growing skill can get. It is never better now than at its best, so the report of
/// today cuts the range of the potential from below.
fn ceiling(now: Reading, best: Reading) -> Guess {
    let (low, high) = (best.low().max(now.low()), best.high().max(now.low()));
    [best.center.max(now.center).clamp(low, high), low, high]
}

/// A player as the club's scouts see him: each skill, and one grade for the whole player.
fn report(lens: &Lens, club: TeamId, id: PlayerId) -> Value {
    let player = lens.player(id);
    let (role, age) = (player.role, player.age(lens.season()));
    let mut now = [[50.0; ATTR_COUNT]; 3];
    let mut best = now;
    for attr in Attr::ALL {
        let reading = lens.reading(club, id, attr);
        let today = [reading.center, reading.low(), reading.high()];
        let peak = if grows(attr, age) {
            ceiling(reading, lens.potential(club, id, attr))
        } else {
            today
        };
        for end in 0..3 {
            now[end][attr.index()] = today[end];
            best[end][attr.index()] = peak[end];
        }
    }
    let skills: &[Attr] = if role.is_pitcher() {
        &PITCHING
    } else {
        &HITTING
    };
    let skills: Map<String, Value> = skills
        .iter()
        .map(|attr| {
            let at = |ends: &[[f64; ATTR_COUNT]; 3]| shown(ends.map(|grades| grades[attr.index()]));
            let potential = grows(*attr, age).then(|| at(&best));
            (attr.name().to_string(), json!([at(&now), potential]))
        })
        .collect();
    let model = ValueModel::first();
    let overall = |ends: [[f64; ATTR_COUNT]; 3]| ends.map(|grades| model.overall(role, &grades));
    let (overall, potential) = (overall(now), overall(best));
    json!({
        "overall": shown(overall), "potential": (potential != overall).then(|| shown(potential)),
        "skills": skills
    })
}

/// My club's scouts at work on the league. They report in ranges in every league.
pub fn scouts(league: &League) -> Lens<'_> {
    league.lens().with_fog()
}

/// Overall and potential for one row of a list.
pub fn summary(lens: &Lens, club: TeamId, id: PlayerId) -> [Value; 2] {
    let mut report = report(lens, club, id);
    ["overall", "potential"].map(|key| report[key].take())
}

/// The scouting part of a player's card.
pub fn card(league: &League, club: TeamId, id: PlayerId) -> Value {
    report(&scouts(league), club, id)
}

/// Everyone in the league, and the next draft class in the order in which the club's scouts
/// would pick. `homes` says where each player is: his club, and if he is on its active roster.
pub fn screen(league: &League, club: TeamId, homes: &BTreeMap<PlayerId, (TeamId, bool)>) -> Value {
    let row = |lens: &Lens, id: PlayerId| {
        let (player, mut row) = (lens.player(id), report(lens, club, id));
        row["id"] = json!(id);
        row["name"] = json!(player.full_name());
        row["position"] = json!(player.role.code());
        row["pitcher"] = json!(player.role.is_pitcher());
        row["age"] = json!(player.age(lens.season()));
        row
    };
    let lens = scouts(league);
    let players: Vec<_> = lens
        .players()
        .map(|player| {
            let (home, mut row) = (homes.get(&player.id), row(&lens, player.id));
            row["club"] = json!(home.map_or("FA", |(t, _)| &league.teams[*t as usize].abbr));
            row["clubs"] = json!(home.map(|(t, _)| *t).into_iter().collect::<Vec<_>>());
            row["level"] = json!(match home {
                Some((_, true)) => "Active",
                Some((_, false)) => "Farm",
                None => "Free agent",
            });
            row
        })
        .collect();
    let class = league.prospects();
    let lens = league.class_lens(&class);
    let order = league.draft_board(&lens, club);
    let lens = lens.with_fog();
    let prospects: Vec<_> = order
        .into_iter()
        .map(|id| {
            let mut row = row(&lens, id);
            row["bats"] = json!(match class[&id].player.bats {
                Bats::Left => "L",
                Bats::Right => "R",
                Bats::Switch => "S",
            });
            row["throws"] = json!(match class[&id].player.throws {
                Hand::Left => "L",
                Hand::Right => "R",
            });
            row["country"] = json!(league.nationality(&class[&id].player).name());
            row["measured"] = measured(&class[&id]);
            row
        })
        .collect();
    json!({ "players": players, "prospects": prospects })
}

/// What My club has told its front office, and where it picks in the draft as things stand.
/// `scouting` is null for a league whose scouts are at none of the three levels.
pub fn office(league: &League, club: TeamId) -> Value {
    let plan = league.offices.get(&club).cloned().unwrap_or_default();
    let level = Difficulty::ALL.into_iter().find(|d| d.fog() == league.fog);
    let order = league.draft_order();
    let turn = |t: TeamId| order.iter().position(|x| *x == t).map(|n| n + 1);
    // Each pick that he holds: its round, its turn in the round, and whose it was.
    let mut picks = league.picks_of(club);
    picks.sort_by_key(|p| (p.round, turn(p.club)));
    let from = |t: TeamId| (t != club).then(|| league.teams[t as usize].name());
    let picks = picks
        .iter()
        .map(|p| json!([p.round + 1, turn(p.club), from(p.club)]));
    json!({
        "board": plan.priority, "autoDraft": plan.auto_draft, "autoTrades": !plan.manual_trades,
        "autoMoves": plan.auto_moves, "offers": !plan.no_offers,
        "autoContracts": plan.auto_contracts, "autoSignings": plan.auto_signings,
        "autoCuts": plan.auto_cuts,
        "scouting": level.map(Difficulty::name),
        "picks": picks.collect::<Vec<_>>(),
        "rounds": OffConfig::default().draft_rounds
    })
}

/// The most prospects a save keeps on a club's board.
const BOARD: usize = 15;

/// Save new orders for My club's front office. The card holds the draft board, seven switches,
/// and how well all scouts see (null: as they do now). The switches: if the assistant makes every
/// pick, if he may trade, if he makes the call-ups, if other clubs may send trade offers, and if
/// the assistant chooses who stays when contracts end, the offers to free agents and the last cuts.
pub fn order(save: &mut Save, league: &mut League, club: TeamId, card: &str) -> Result<(), String> {
    type Card = (Vec<PlayerId>, [bool; 7], Option<String>);
    let (board, switches, scouting): Card =
        serde_json::from_str(card).map_err(|_| "Unreadable orders.")?;
    let [
        auto_draft,
        auto_trades,
        auto_moves,
        offers,
        auto_contracts,
        auto_signings,
        auto_cuts,
    ] = switches;
    let class = league.prospects();
    let different: BTreeSet<_> = board.iter().collect();
    if board.len() > BOARD
        || different.len() != board.len()
        || !different.iter().all(|id| class.contains_key(id))
    {
        return Err("Choose up to 15 different prospects of this draft class.".into());
    }
    let fog = match scouting {
        None => league.fog,
        Some(name) => {
            let level = Difficulty::ALL.into_iter().find(|d| d.name() == name);
            FogConfig::for_difficulty(level.ok_or("Choose Easy, Normal or Hard.")?)
        }
    };
    let plan = Office {
        manual_trades: !auto_trades,
        auto_draft,
        auto_moves,
        no_offers: !offers,
        auto_contracts,
        auto_signings,
        auto_cuts,
        priority: board,
        ..Default::default()
    };
    if league.offices.get(&club).is_some_and(|o| o.winter.begun()) {
        return Err("Finish the off-season first.".into());
    }
    save.set_office(league, club, plan, fog)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn league() -> League {
        League::new(11, 2, 2).unwrap()
    }

    /// Every report holds the truth, says which skills are measured, and never gives a true
    /// grade as anything but a range. Unlike the reports, the test may look at the truth.
    #[test]
    fn a_report_holds_the_truth_in_a_range() {
        let mut league = league();
        for fog in Difficulty::ALL
            .map(Difficulty::fog)
            .into_iter()
            .chain([FogConfig::off()])
        {
            league.fog = fog;
            let lens = scouts(&league);
            let (mut open, mut closed) = (0, 0);
            for (id, person) in &league.people {
                let role = person.player.role;
                let holds = |range: &Value, truth: f64| {
                    let ends: Vec<f64> = serde_json::from_value(range.clone()).unwrap();
                    let truth = truth.clamp(20.0, 80.0);
                    let (low, high) = (ends[ends.len().min(2) - 1], ends[ends.len() - 1]);
                    assert!(
                        low - 0.5 <= truth && truth <= high + 0.5,
                        "{truth} in {range}"
                    );
                    assert!(
                        ends.len() == 1 || low <= ends[0] && ends[0] <= high,
                        "{range}"
                    );
                    ends
                };
                let report = report(&lens, 0, *id);
                for (name, skill) in report["skills"].as_object().unwrap() {
                    let attr = *Attr::ALL.iter().find(|a| a.name() == name).unwrap();
                    let now = holds(&skill[0], person.attrs.grade(attr, role));
                    assert_eq!(now.len(), if attr.measurable() { 1 } else { 3 }, "{name}");
                    if skill[1].is_null() {
                        closed += 1;
                    } else {
                        // A club that teaches well can bring him past the best he was born for.
                        let born = person.blueprint.peak.grade(attr, role);
                        let best = holds(&skill[1], born.max(person.attrs.grade(attr, role)));
                        assert!(
                            best[0] >= now[0] || best[0] == best[2],
                            "{name}: {now:?} {best:?}"
                        );
                        open += 1;
                    }
                }
                let model = ValueModel::first();
                let truth = model.overall(role, &person.attrs.grades(role));
                assert_eq!(holds(&report["overall"], truth).len(), 3);
            }
            assert!(open > 0 && closed > 0);
        }
    }

    #[test]
    fn orders_are_kept_and_wrong_ones_change_nothing() {
        let dir = std::env::temp_dir().join(format!("three-office-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("league.bbl");
        let mut league = league();
        let mut save = Save::create(&file, &league).unwrap();
        let before = office(&league, 1);
        assert_eq!(before["scouting"], "Normal");
        assert_eq!(
            (&before["autoDraft"], &before["autoTrades"]),
            (&json!(false), &json!(true))
        );
        let class: Vec<_> = league.prospects().into_keys().collect();
        let mut give = |league: &mut League, board: &[PlayerId], scouting: Value| {
            let switches = [false, false, true, false, true, false, true];
            let card = json!([board, switches, scouting]);
            order(&mut save, league, 1, &card.to_string())
        };
        for board in [vec![class[0], class[0]], vec![1], class[..16].to_vec()] {
            assert!(give(&mut league, &board, Value::Null).is_err());
        }
        assert!(give(&mut league, &[], json!("Perfect")).is_err());
        assert_eq!(office(&league, 1), before);
        let board = [class[3], class[1]];
        give(&mut league, &board, json!("Hard")).unwrap();
        give(&mut league, &board, Value::Null).unwrap();
        save.close().unwrap();
        let (save, loaded) = Save::open_read_only(&file).unwrap();
        let after = office(&loaded, 1);
        assert_eq!(after, office(&league, 1));
        assert_eq!(
            (&after["board"], &after["scouting"]),
            (&json!(board), &json!("Hard"))
        );
        assert_eq!(after["autoTrades"], false);
        assert_eq!(
            (&before["autoMoves"], &after["autoMoves"]),
            (&json!(false), &json!(true))
        );
        assert_eq!(
            (&before["offers"], &after["offers"]),
            (&json!(true), &json!(false))
        );
        for (job, now) in [
            ("autoContracts", true),
            ("autoSignings", false),
            ("autoCuts", true),
        ] {
            assert_eq!((&before[job], &after[job]), (&json!(false), &json!(now)));
        }
        assert!(save.verify().unwrap().faults.is_empty());
        save.close().unwrap();
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn the_class_is_listed_in_the_order_the_scouts_draft_it() {
        let league = league();
        let all = screen(&league, 0, &BTreeMap::new());
        let ids = |key: &str| -> Vec<PlayerId> {
            let rows = all[key].as_array().unwrap().iter();
            rows.map(|r| r["id"].as_u64().unwrap() as PlayerId)
                .collect()
        };
        let class = league.prospects();
        assert_eq!(
            ids("prospects"),
            league.draft_board(&league.class_lens(&class), 0)
        );
        assert_eq!(ids("prospects").len(), class.len());
        assert_eq!(ids("players").len(), league.people.len());
        assert!(
            all["players"]
                .as_array()
                .unwrap()
                .iter()
                .all(|p| p["club"] == "FA")
        );
    }
}
