//! The Front office screen (league-spec §6, §7.4, §11): every club's contracts, cap room and
//! general manager, trades, a signing during the season, and My club's own choices in the
//! winter. Money is in the league's units of $10,000. Skills are My club's scouts' reports, and
//! the other general managers answer through the same code as for each other.
use super::stats::homes;
use super::{Level, club_name, player_refs, scouting, season_line};
use bb_league::{
    money::{Books, Money},
    offseason::{OffConfig, OffError, WinterPlan, WinterStep},
    picks::Pick,
    player::{PlayerId, TeamId},
    save::Save,
    scout::Lens,
    season::League,
    signing::SignError,
    trade::{Item, Offer, Reject, Verdict},
};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

/// The seasons a contract may run.
const SEASONS: i32 = 5;

fn abbr(league: &League, club: TeamId) -> &str {
    &league.teams[club as usize].abbr
}

/// A player as the front office lists him.
fn row(lens: &Lens, club: TeamId, id: PlayerId) -> Value {
    let player = lens.player(id);
    let [overall, potential] = scouting::summary(lens, club, id);
    json!({
        "id": id, "name": player.full_name(), "position": player.role.code(),
        "pitcher": player.role.is_pitcher(), "age": player.age(lens.season()),
        "overall": overall, "potential": potential
    })
}

/// The contract in a player's row. `last` is the last season it pays. A rookie whose clock has
/// not started has none: his deal renews each winter.
fn contract(row: &mut Value, books: &Books, id: PlayerId) {
    if let Some(c) = books.contracts.get(&id) {
        row["salary"] = json!(c.salary);
        row["last"] = json!((!c.unclocked()).then(|| c.last()));
        row["rookie"] = json!(c.rookie);
    }
}

/// What a club's contracts and its cut players charge in each season from `first`.
fn charges(league: &League, club: TeamId, first: i32) -> Value {
    let ids = &league.clubs[club as usize];
    let seasons = first..first + SEASONS;
    let dead = |s| league.books.dead.get(&(club, s)).copied().unwrap_or(0);
    json!({
        "payroll": seasons.clone().map(|s| league.books.payroll(club, ids, s)).collect::<Vec<_>>(),
        "dead": seasons.map(dead).collect::<Vec<_>>()
    })
}

/// The first season that money and contracts are shown for: this one, or the next one when the
/// season is over.
fn first_season(league: &League) -> i32 {
    league.season + i32::from(league.season_over())
}

/// The trade that another club offers to `club`, what it does to both, and what my assistant says.
fn offer(league: &League, club: TeamId) -> Option<Value> {
    let offer = &league.open_offer().filter(|x| x.offer.b == club)?.offer;
    let mut out = effects(league, club, offer).ok()?;
    out["club"] = json!(offer.a);
    out["get"] = json!(goods(&offer.a_gives, &offer.a_picks));
    out["give"] = json!(goods(&offer.b_gives, &offer.b_picks));
    out["advice"] = json!(match league.advice(offer) {
        Verdict::Yes => "Your assistant would take it.",
        Verdict::Close(_) =>
            "Your assistant says that it is close, but he would want a little more.",
        Verdict::No(_) => "Your assistant would refuse it.",
    });
    Some(out)
}

/// A manager: who he is, his record, and since when he has his club (or the last season before
/// he left one).
fn skipper(league: &League, id: u32) -> Value {
    let man = &league.skippers.men[id as usize];
    let [w, l] = league.manager_record(id);
    json!({
        "id": id, "name": man.name(), "age": man.age(league.season), "style": man.style.name(),
        "since": man.since, "w": w, "l": l
    })
}

/// Every contract and free agent, every club's cap and its general manager's style.
pub fn market(league: &League, club: TeamId) -> Value {
    let lens = scouting::scouts(league);
    let homes = homes(league);
    let teaching = league.teaching();
    let clubs: Vec<_> = league
        .teams
        .iter()
        .map(|team| {
            let gm = league.gms[team.id as usize];
            let mut row = charges(league, team.id, first_season(league));
            row["id"] = json!(team.id);
            row["style"] = json!(gm.personality.name());
            row["mode"] = json!(gm.mode.name());
            row["manager"] = json!(league.managers[team.id as usize].name());
            row["teaching"] = json!(teaching[team.id as usize]);
            if let Some(id) = league.skippers.of(team.id) {
                row["skipper"] = skipper(league, id);
            }
            row
        })
        .collect();
    let players: Vec<_> = homes
        .iter()
        .map(|(id, (home, active))| {
            let mut row = row(&lens, club, *id);
            row["club"] = json!(home);
            row["active"] = json!(active);
            contract(&mut row, &league.books, *id);
            row
        })
        .collect();
    let free: Vec<_> = league
        .free_agents
        .iter()
        .map(|id| {
            let mut row = row(&lens, club, *id);
            let least = league.money.min_salary;
            row["ask"] = json!(league.books.asks.get(id).copied().unwrap_or(least));
            row
        })
        .collect();
    let floor = league.floor();
    let picks = (0..league.teams.len() as TeamId).flat_map(|t| {
        let held = floor.picks(t).into_iter();
        held.map(move |p| (t, p))
    });
    let picks = picks.map(|(holder, pick)| {
        json!({
            "id": pick.code(), "club": holder, "name": league.pick_label(holder, pick),
            "turn": floor.turn(pick), "known": league.season_over()
        })
    });
    let men = league.skippers.men.iter().enumerate();
    let skippers = men
        .filter(|(_, m)| m.is_free())
        .map(|(id, _)| skipper(league, id as u32));
    json!({
        "season": first_season(league), "cap": league.money.cap,
        "picks": picks.collect::<Vec<_>>(),
        "offer": offer(league, club), "tradeOpen": league.trade_window_open(),
        "deadline": league.trade_cfg.deadline(league.schedule.days),
        "clubs": clubs, "players": players, "free": free,
        "skippers": skippers.collect::<Vec<_>>()
    })
}

/// Something in a trade as the screen writes it: a player's number, or the code of a pick
/// ("3-0", [`Pick::code`]).
#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum Good {
    Player(PlayerId),
    Pick(String),
}

/// Another club, and what each side gives.
pub type Deal = (TeamId, Vec<Good>, Vec<Good>);

fn offered(club: TeamId, (b, mine, theirs): Deal) -> Result<Offer, String> {
    let mut offer = Offer {
        a: club,
        b,
        ..Offer::default()
    };
    for (from, goods) in [(club, mine), (b, theirs)] {
        for good in goods {
            let item = match good {
                Good::Player(id) => Item::Player(id),
                Good::Pick(code) => {
                    Item::Pick(Pick::from_code(&code).ok_or("Choose a pick of the next draft.")?)
                }
            };
            offer = offer.with(from, item);
        }
    }
    Ok(offer)
}

/// One side of a trade for the screen, written as [`Good`]s.
fn goods(players: &[PlayerId], picks: &[Pick]) -> Vec<Value> {
    let picks = picks.iter().map(|p| json!(p.code()));
    players.iter().map(|id| json!(id)).chain(picks).collect()
}

/// What a trade does to both clubs, seen from club `mine`.
fn effects(league: &League, mine: TeamId, offer: &Offer) -> Result<Value, Reject> {
    let mut after = league.clone();
    let record = after.trade(offer)?;
    let of = |moves: &[(TeamId, PlayerId)], t: TeamId| {
        let ids = moves.iter().filter(|m| m.0 == t).map(|m| m.1);
        player_refs(league, &ids.collect::<Vec<_>>())
    };
    let side = |t: TeamId| {
        let mut out = charges(&after, t, first_season(league));
        out["cut"] = json!(of(&record.cut, t));
        out["signed"] = json!(of(&record.signed, t));
        out
    };
    let other = if offer.a == mine { offer.b } else { offer.a };
    Ok(json!({ "mine": side(mine), "theirs": side(other) }))
}

/// The other general manager's answer to an offer: yes, close or no, and why. For a yes, what
/// else the trade does to both clubs. For the others, the one more player or pick of mine that would
/// make it a yes.
pub fn deal(league: &League, club: TeamId, deal: Deal) -> Result<Value, String> {
    let offer = offered(club, deal)?;
    if !league.trade_window_open() {
        return Err("The trade window is closed.".into());
    }
    let floor = league.floor();
    let mut answer = floor.answer(offer.b, &offer);
    let mut out = json!({});
    if answer == Verdict::Yes {
        match effects(league, club, &offer) {
            Err(reason) => answer = Verdict::No(reason),
            Ok(both) => out = both,
        }
    }
    let (word, reason) = match answer {
        Verdict::Yes => ("yes", None),
        Verdict::Close(r) => ("close", Some(r)),
        Verdict::No(r) => ("no", Some(r)),
    };
    out["answer"] = json!(word);
    out["reason"] = json!(reason.map(|r| r.sentence()));
    if answer != Verdict::Yes {
        let add = floor.what_would_it_take(club, &offer);
        out["add"] = json!(add.map(|item| match item {
            Item::Player(id) => player_refs(league, &[id]).remove(0),
            Item::Pick(p) => json!({ "id": p.code(), "name": league.pick_name(club, p) }),
        }));
    }
    Ok(out)
}

/// The best offers of the other clubs for one of my players.
pub fn shop(league: &League, club: TeamId, player: PlayerId) -> Result<Value, String> {
    if !league.trade_window_open() {
        return Err("The trade window is closed.".into());
    }
    if !league.clubs[club as usize].contains(&player) {
        return Err("Choose a player of your club.".into());
    }
    let offers = league.floor().shop(club, player);
    let offers = offers
        .iter()
        .map(|(o, _)| json!({ "club": o.b, "get": goods(&o.b_gives, &o.b_picks) }));
    Ok(json!({ "player": player, "offers": offers.collect::<Vec<_>>() }))
}

pub fn trade(save: &mut Save, league: &mut League, club: TeamId, card: &str) -> Result<(), String> {
    let deal: Deal = serde_json::from_str(card).map_err(|_| "Unreadable trade.")?;
    save.trade(league, &offered(club, deal)?)
        .map_err(|e| e.to_string())?
        .map(|_| ())
        .map_err(|r| r.sentence().into())
}

/// My answer to the trade that another club offers: `true` or `false`.
pub fn answer(
    save: &mut Save,
    league: &mut League,
    _club: TeamId,
    card: &str,
) -> Result<(), String> {
    let yes: bool = serde_json::from_str(card).map_err(|_| "Unreadable answer.")?;
    save.answer_offer(league, yes)
        .map_err(|e| e.to_string())?
        .ok_or("That offer is over.")?
        .map_err(|r| r.sentence().into())
}

fn refusal(e: SignError) -> String {
    match e {
        SignError::SeasonOver => "The season is over. Sign players in the off-season.".into(),
        SignError::NotFree => "He is not a free agent.".into(),
        SignError::NotOnClub => "Choose a player of your club to release.".into(),
        SignError::Cap { over } => format!(
            "You are {} over the cap with him.",
            bb_league::money::show(over)
        ),
        SignError::Shape => "That leaves you with too few pitchers or too few hitters. Release a player of the same kind.".into(),
    }
}

/// What it does to my club to sign free agent `id` and release `cut`.
pub fn signing(
    league: &League,
    club: TeamId,
    id: PlayerId,
    cut: PlayerId,
) -> Result<Value, String> {
    let mut after = league.clone();
    let signing = after.sign_free_agent(club, id, cut).map_err(refusal)?;
    let mut out = charges(&after, club, league.season);
    out["salary"] = json!(signing.salary);
    out["deadMoney"] = json!(signing.dead_money);
    out["active"] = json!(signing.active);
    Ok(out)
}

pub fn sign(save: &mut Save, league: &mut League, club: TeamId, card: &str) -> Result<(), String> {
    let [id, cut]: [PlayerId; 2] = serde_json::from_str(card).map_err(|_| "Unreadable signing.")?;
    save.sign_free_agent(league, club, id, cut)
        .map_err(|e| e.to_string())?
        .map(|_| ())
        .map_err(refusal)
}

// ---- The winter ----

/// The step to choose (0 the contracts that ended, then the rounds of free agency, then the last
/// cuts), the players with a salary and a number of seasons (which a cut does not use), and if
/// the rounds after this one stay empty. When the contracts that ended are his assistant's job
/// ([`Office::auto_contracts`]), step 0 has no players: it lets the winter go on.
pub type Choice = (usize, Vec<(PlayerId, Money, u8)>, bool);

/// My club's plan with this choice added.
fn chosen(league: &League, club: TeamId, choice: Choice) -> Result<WinterPlan, String> {
    let (step, players, last) = choice;
    let mut plan = league
        .offices
        .get(&club)
        .map(|o| o.winter.clone())
        .unwrap_or_default();
    let jobs = league.offices.get(&club).cloned().unwrap_or_default();
    let rounds = league.money.fa_rounds as usize;
    let now = match plan.begun() {
        false => 0,
        true if jobs.auto_signings => rounds + 1,
        true => 1 + plan.offers.len(),
    };
    if step != now || plan.cuts.is_some() || step > rounds && jobs.auto_cuts {
        return Err("This step of the off-season is over.".into());
    }
    if step == 0 && jobs.auto_contracts {
        if !players.is_empty() {
            return Err("Your assistant chooses who stays.".into());
        }
        plan.assistant_kept = true;
    } else if step > rounds {
        plan.cuts = Some(players.into_iter().map(|(id, ..)| id).collect());
    } else if step == 0 {
        plan.keep = Some(players.into_iter().map(|(id, _, y)| (id, y)).collect());
    } else {
        let offers = players.into_iter().map(|(id, s, y)| (id, (s, y)));
        plan.offers.push(offers.collect());
        if last {
            plan.offers.resize(rounds, BTreeMap::new());
        }
    }
    Ok(plan)
}

/// Would the league take this choice? If not, whose terms are the trouble.
pub fn check(league: &League, club: TeamId, choice: Choice) -> Result<Value, String> {
    let mut trial = league.clone();
    trial.offices.entry(club).or_default().winter = chosen(league, club, choice)?;
    let (_, rep) = trial
        .winter(club, &OffConfig::default())
        .map_err(|e| match e {
            OffError::SeasonNotOver => "The off-season has not started.",
            _ => "The league cannot fill every club after this. Release fewer players.",
        })?;
    let refused = rep.refused.iter().filter(|(t, _)| *t == club);
    let refused: Vec<_> = refused.map(|(_, id)| *id).collect();
    Ok(json!({ "refused": player_refs(league, &refused) }))
}

pub fn choose(
    save: &mut Save,
    league: &mut League,
    club: TeamId,
    card: &str,
) -> Result<(), String> {
    let choice: Choice = serde_json::from_str(card).map_err(|_| "Unreadable choice.")?;
    let plan = chosen(league, club, choice)?;
    let refused = save
        .set_winter(league, club, plan, &OffConfig::default())
        .map_err(|e| e.to_string())?;
    if refused.is_empty() {
        Ok(())
    } else {
        Err("The rules do not allow all of these.".into())
    }
}

/// The winter as far as My club has chosen: what has happened, and the players to choose from
/// now. `step` counts as in [`Choice`]. After the last cuts it shows the club that starts the
/// next season.
pub fn winter(league: &League, club: TeamId) -> Result<Value, String> {
    let cfg = OffConfig::default();
    let (after, rep) = league
        .winter(club, &cfg)
        .map_err(|_| "The off-season starts after the championship.")?;
    let next = league.season + 1;
    let lens = Lens::new(
        &after.people,
        &after.clubs,
        after.exposure.clone(),
        after.seeds.stream(),
        after.fog,
        next,
    )
    .with_fog();
    let plan = league.offices.get(&club).map(|o| &o.winter);
    let rounds = league.money.fa_rounds as usize;
    let step = match &rep.awaiting {
        Some(a) => match a.step {
            WinterStep::Contracts => 0,
            WinterStep::FreeAgents(round) => 1 + round as usize,
            WinterStep::Cuts => rounds + 1,
        },
        None => rounds + 2,
    };
    let jobs = league.offices.get(&club).cloned().unwrap_or_default();
    // Whom the front office would cut, or whom the assistant keeps.
    let advice: BTreeSet<PlayerId> = if step == 0 && jobs.auto_contracts {
        let mut trial = league.clone();
        let plan = &mut trial.offices.entry(club).or_default().winter;
        plan.assistant_kept = true;
        let (_, rep) = trial
            .winter(club, &cfg)
            .map_err(|_| "The league cannot fill every club.")?;
        let mine = rep.resigned.iter().filter(|(t, _)| *t == club);
        mine.map(|(_, id)| *id).collect()
    } else if step == rounds + 1 {
        let mut trial = league.clone();
        trial.offices.entry(club).or_default().winter.cuts = Some(BTreeSet::new());
        let (_, rep) = trial
            .winter(club, &cfg)
            .map_err(|_| "The league cannot fill every club.")?;
        let mine = rep.cut.iter().filter(|(t, _)| *t == club);
        mine.map(|(_, id)| *id).collect()
    } else {
        BTreeSet::new()
    };
    let home = |id: PlayerId| league.clubs.iter().position(|c| c.contains(&id));
    let asks: Vec<_> = rep
        .awaiting
        .iter()
        .flat_map(|a| &a.asks)
        .map(|(id, ask, years)| {
            let mut row = row(&lens, club, *id);
            row["ask"] = json!(ask);
            row["years"] = json!(years);
            row["was"] = json!(league.books.contracts.get(id).map(|c| c.salary));
            row["from"] = json!(home(*id).map(|t| abbr(league, t as TeamId)));
            row["season"] = season_line(league, *id, Level::Big);
            row["new"] = json!(!league.people.contains_key(id));
            row["advice"] = json!(advice.contains(id));
            row
        })
        .collect();
    let roster: Vec<_> = after.clubs[club as usize]
        .iter()
        .map(|id| {
            let mut row = row(&lens, club, *id);
            contract(&mut row, &after.books, *id);
            // This winter's rookies have no page before the next season.
            row["new"] = json!(!league.people.contains_key(id));
            row["advice"] = json!(advice.contains(id));
            row
        })
        .collect();
    let mine = |moves: &[(TeamId, PlayerId)]| {
        let ids = moves.iter().filter(|m| m.0 == club).map(|m| m.1);
        player_refs(&after, &ids.collect::<Vec<_>>())
    };
    let signings: Vec<_> = rep
        .fa_signed
        .iter()
        .map(|(t, id, round)| {
            // A player who was cut again has no contract left to show.
            let terms = after.books.contracts.get(id);
            json!({
                "id": id, "name": after.name_of(*id), "new": !league.people.contains_key(id), "club": t, "clubName": club_name(league, *t),
                "round": round + 1, "position": after.people[id].player.role.code(),
                "salary": terms.map(|c| c.salary), "years": terms.map(|c| c.years)
            })
        })
        .collect();
    let offers: Vec<_> = plan
        .iter()
        .flat_map(|p| p.offers.iter().enumerate())
        .flat_map(|(round, offers)| offers.iter().map(move |(id, terms)| (round, id, terms)))
        .map(|(round, id, (salary, years))| {
            json!({
                "round": round + 1, "id": id, "name": after.name_of(*id),
                "salary": salary, "years": years
            })
        })
        .collect();
    let retired = rep.retired_old.iter().filter(|(t, _)| *t == club);
    let retired: Vec<_> = retired.map(|(_, id)| *id).collect();
    Ok(json!({
        "season": next, "step": step, "rounds": rounds,
        "assistant": {
            "contracts": jobs.auto_contracts, "signings": jobs.auto_signings, "cuts": jobs.auto_cuts
        },
        "room": rep.awaiting.as_ref().map(|a| a.room),
        "least": league.money.min_salary, "most": league.money.max_salary,
        "cap": league.money.cap, "charges": charges(&after, club, next),
        "maxKind": cfg.max_kind(), "minKind": cfg.min_kind,
        "places": if step == 0 || step > rounds { league.money.contracts } else { league.money.draft_places(league.picks_of(club).len()) },
        "asks": asks, "roster": roster, "signings": signings, "offers": offers,
        "retired": player_refs(league, &retired),
        "kept": mine(&rep.resigned), "left": mine(&rep.released), "drafted": mine(&rep.drafted),
        "cut": mine(&rep.cut),
        "filled": mine(&[&rep.signed[..], &rep.undrafted[..]].concat())
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("three-front-{}-{name}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        dir
    }

    fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
        value[key].as_array().unwrap()
    }

    fn id(value: &Value) -> PlayerId {
        value["id"].as_u64().unwrap() as PlayerId
    }

    /// The other general manager's answer to a trade that the screen writes.
    fn asked(league: &League, card: Value) -> Value {
        deal(league, 1, serde_json::from_value(card).unwrap()).unwrap()
    }

    /// Does the screen show this player or pick on club `club`?
    fn on(shown: &Value, club: TeamId, good: &Value) -> bool {
        let all = list(shown, "players").iter().chain(list(shown, "picks"));
        all.into_iter()
            .any(|x| x["id"] == *good && x["club"] == club)
    }

    /// The contracts on the screen add up to each club's payroll. An offer that another club
    /// makes is one that it accepts, a refusal has a reason, and what a trade and a signing
    /// promise is what the save then holds.
    #[test]
    fn trades_and_signings_do_what_the_screen_said() {
        let dir = folder("deals");
        let mut league = League::new(11, 2, 2).unwrap();
        let mut save = Save::create(&dir.join("league.bbl"), &league).unwrap();
        let shown = market(&league, 1);
        for club in list(&shown, "clubs") {
            let held = list(&shown, "players").iter();
            let held = held.filter(|p| p["club"] == club["id"]);
            let paid: u64 = held.map(|p| p["salary"].as_u64().unwrap()).sum();
            let dead = club["dead"][0].as_u64().unwrap();
            assert_eq!(club["payroll"][0], paid + dead);
        }
        assert_eq!(list(&shown, "free").len(), league.free_agents.len());

        let mine = league.clubs[1].clone();
        assert!(shop(&league, 1, league.clubs[0][0]).is_err());
        let offers = mine.iter().find_map(|p| {
            let answer = shop(&league, 1, *p).unwrap();
            let offer = list(&answer, "offers").first()?.clone();
            Some((*p, offer["get"].clone()))
        });
        let (give, get) = offers.expect("nobody wants any player of the club");
        let yes = asked(&league, json!([0, [give], get]));
        assert_eq!(
            (&yes["answer"], &yes["reason"]),
            (&json!("yes"), &Value::Null)
        );

        // Ask for one player after another for nothing. Not all of them are free.
        let answers = league.clubs[0]
            .iter()
            .map(|p| (*p, asked(&league, json!([0, [], [p]]))));
        let refused: Vec<_> = answers.filter(|(_, a)| a["answer"] != "yes").collect();
        assert!(!refused.is_empty());
        for (wanted, answer) in &refused {
            assert!(answer["reason"].as_str().unwrap().ends_with('.'));
            if !answer["add"].is_null() {
                let more = asked(&league, json!([0, [answer["add"]["id"]], [wanted]]));
                assert_eq!(more["answer"], "yes");
            }
        }
        let bad = json!([0, [], [refused[0].0]]).to_string();
        assert!(trade(&mut save, &mut league, 1, &bad).is_err());
        assert!(trade(&mut save, &mut league, 1, "[]").is_err());
        assert_eq!(league.clubs[1], mine);

        trade(
            &mut save,
            &mut league,
            1,
            &json!([0, [give], get]).to_string(),
        )
        .unwrap();
        let after = market(&league, 1);
        assert!(
            get.as_array().unwrap().iter().all(|x| on(&after, 1, x)),
            "{get}"
        );
        assert_eq!(after["clubs"][1]["payroll"], yes["mine"]["payroll"]);
        assert_eq!(after["clubs"][0]["payroll"], yes["theirs"]["payroll"]);

        let free = list(&after, "free")
            .iter()
            .min_by_key(|p| p["ask"].as_u64());
        let free = free.unwrap();
        let same = |p: &&Value| p["club"] == 1 && p["pitcher"] == free["pitcher"];
        let cut = list(&after, "players").iter().find(same).unwrap();
        let terms = signing(&league, 1, id(free), id(cut)).unwrap();
        assert_eq!(terms["salary"], free["ask"]);
        let card = json!([id(free), id(cut)]).to_string();
        sign(&mut save, &mut league, 1, &card).unwrap();
        assert_eq!(market(&league, 1)["clubs"][1]["payroll"], terms["payroll"]);
        assert!(sign(&mut save, &mut league, 1, &card).is_err());

        // A pick changes hands, and the screens tell whose it was.
        assert_eq!(list(&after, "picks").len(), 10);
        let pick = json!("1-4");
        assert!(on(&after, 1, &pick));
        for (from, to) in [(1, 0), (0, 1)] {
            let offer = Offer {
                a: from,
                b: to,
                a_picks: vec![Pick { round: 4, club: 1 }],
                ..Offer::default()
            };
            save.trade(&mut league, &offer).unwrap().unwrap();
            let shown = market(&league, 1);
            assert!(on(&shown, to, &pick) && !on(&shown, from, &pick));
            let rows = list(&shown, "picks").iter();
            let name = rows.filter(|p| p["id"] == pick).map(|p| &p["name"]).next();
            let of = format!("5th-round pick of the {}", league.teams[1].name());
            let own = json!("5th-round pick");
            assert_eq!(name, Some(&if to == 1 { own } else { json!(of) }));
            let told = super::super::alerts(&league, 1).join(" ");
            assert!(told.contains("5th-round pick"), "{told}");
            let office = scouting::office(&league, 1);
            assert_eq!(list(&office, "picks").len(), league.picks_of(1).len());
        }
        let bad = json!([0, ["x"], []]);
        assert!(deal(&league, 1, serde_json::from_value(bad).unwrap()).is_err());
        assert!(winter(&league, 1).is_err(), "the season is not over");
        assert!(save.verify().unwrap().faults.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The off-season on the screen, step by step, to the club that starts the next season.
    #[test]
    fn the_winter_goes_one_step_at_a_time() {
        let dir = folder("winter");
        // Two more picks, so that the club can hold 53 players until the last cuts. It needs the
        // cap room for them, so this looks for a league where it has that.
        let gift = Offer {
            a: 1,
            b: 0,
            a_picks: [0, 1].map(|round| Pick { round, club: 1 }).to_vec(),
            ..Offer::default()
        };
        let (mut save, mut league) = (11..=40)
            .find_map(|seed| {
                let mut league = League::new(seed, 2, 1).unwrap();
                let file = dir.join(format!("league{seed}.bbl"));
                let mut save = Save::create(&file, &league).unwrap();
                while save.advance_day(&mut league, 4).unwrap() {}
                let made = save.trade(&mut league, &gift).unwrap();
                made.is_ok().then_some((save, league))
            })
            .expect("a league whose first club has cap room");
        let rounds = league.money.fa_rounds as usize;
        let cheapest = |view: &Value| {
            let asks = list(view, "asks").iter();
            let cheap = asks.min_by_key(|p| p["ask"].as_u64()).unwrap();
            (id(cheap), cheap["ask"].as_u64().unwrap() as Money)
        };

        let view = winter(&league, 0).unwrap();
        assert_eq!(
            (&view["step"], &view["season"]),
            (&json!(0), &json!(league.season + 1))
        );
        let (kept, ask) = cheapest(&view);
        let choice =
            |step: usize, id: PlayerId, ask: Money, last: bool| (step, vec![(id, ask, 1)], last);
        assert!(check(&league, 0, choice(1, kept, ask, false)).is_err());
        let stranger = league.clubs[1][0];
        let answer = check(&league, 0, choice(0, stranger, ask, false)).unwrap();
        assert_eq!(id(&answer["refused"][0]), stranger);
        assert_eq!(
            check(&league, 0, choice(0, kept, ask, false)).unwrap()["refused"],
            json!([])
        );
        let card = |choice: Choice| json!(choice).to_string();
        assert!(
            choose(
                &mut save,
                &mut league,
                0,
                &card(choice(0, stranger, ask, false))
            )
            .is_err()
        );
        choose(
            &mut save,
            &mut league,
            0,
            &card(choice(0, kept, ask, false)),
        )
        .unwrap();

        let view = winter(&league, 0).unwrap();
        assert_eq!(view["step"], 1);
        assert_eq!(view["places"], 53);
        assert_eq!(list(&view, "drafted").len(), 7);
        assert_eq!(
            list(&view, "kept").iter().map(id).collect::<Vec<_>>(),
            [kept]
        );
        assert!(!list(&view, "drafted").is_empty());
        let (wanted, ask) = cheapest(&view);
        choose(
            &mut save,
            &mut league,
            0,
            &card(choice(1, wanted, ask, true)),
        )
        .unwrap();
        assert!(
            choose(
                &mut save,
                &mut league,
                0,
                &card(choice(1, wanted, ask, true))
            )
            .is_err()
        );

        // The last cuts: as the front office would, and nobody else's players.
        let view = winter(&league, 0).unwrap();
        assert_eq!(view["step"], rounds + 1);
        let roster = list(&view, "roster");
        let advice: Vec<_> = roster
            .iter()
            .filter(|p| p["advice"] == true)
            .map(id)
            .collect();
        let places = view["places"].as_u64().unwrap() as usize;
        assert_eq!(advice.len(), roster.len().saturating_sub(places));
        let cuts = |ids: &[PlayerId]| -> Choice {
            (
                rounds + 1,
                ids.iter().map(|id| (*id, 0, 1)).collect(),
                false,
            )
        };
        let answer = check(&league, 0, cuts(&[stranger])).unwrap();
        assert_eq!(id(&answer["refused"][0]), stranger);
        choose(&mut save, &mut league, 0, &card(cuts(&advice))).unwrap();
        assert!(choose(&mut save, &mut league, 0, &card(cuts(&advice))).is_err());

        let view = winter(&league, 0).unwrap();
        assert_eq!(
            (&view["step"], &view["room"]),
            (&json!(rounds + 2), &Value::Null)
        );
        let gone: BTreeSet<_> = list(&view, "cut").iter().map(id).collect();
        assert_eq!(gone, advice.into_iter().collect());
        assert_eq!(id(&view["offers"][0]), wanted);
        assert!(list(&view, "signings").iter().any(|s| id(s) == wanted));
        let shown: BTreeSet<_> = list(&view, "roster").iter().map(id).collect();
        save.offseason(&mut league, &OffConfig::default()).unwrap();
        assert_eq!(shown, league.clubs[0].iter().copied().collect());
        let paid = market(&league, 0)["clubs"][0]["payroll"].clone();
        assert_eq!(paid, view["charges"]["payroll"]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The jobs that he gave to his assistant: the screen shows whom the assistant keeps, and
    /// goes on to the step that is still his own.
    #[test]
    fn the_assistant_does_his_steps_of_the_winter() {
        let dir = folder("assistant");
        let mut league = League::new(11, 2, 1).unwrap();
        let mut save = Save::create(&dir.join("league.bbl"), &league).unwrap();
        while save.advance_day(&mut league, 4).unwrap() {}
        let order = json!([[], [true, true, false, true, true, true, false], null]);
        scouting::order(&mut save, &mut league, 0, &order.to_string()).unwrap();
        let rounds = league.money.fa_rounds as usize;
        let view = winter(&league, 0).unwrap();
        assert_eq!(
            (&view["step"], &view["assistant"]),
            (
                &json!(0),
                &json!({ "contracts": true, "signings": true, "cuts": false })
            )
        );
        let stay: BTreeSet<_> = list(&view, "asks")
            .iter()
            .filter(|p| p["advice"] == true)
            .map(id)
            .collect();
        let one = (id(&list(&view, "asks")[0]), 100, 1);
        assert!(check(&league, 0, (0, vec![one], false)).is_err());
        let go = json!((0, Vec::<PlayerId>::new(), false)).to_string();
        choose(&mut save, &mut league, 0, &go).unwrap();
        let view = winter(&league, 0).unwrap();
        assert_eq!(view["step"], rounds + 1);
        assert_eq!(stay, list(&view, "kept").iter().map(id).collect());
        assert!(check(&league, 0, (1, vec![], false)).is_err());
        let last = json!((rounds + 1, Vec::<PlayerId>::new(), false)).to_string();
        choose(&mut save, &mut league, 0, &last).unwrap();
        assert_eq!(winter(&league, 0).unwrap()["step"], rounds + 2);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// The offer of another club is on the screen with what it does to both clubs. One answer
    /// ends it. After the last game the screen counts from the next season, and the trades go on.
    #[test]
    fn an_offer_is_answered_once_and_trades_go_on_after_the_season() {
        use bb_league::trade::{Answer, OfferToMe};
        let dir = folder("offer");
        let mut league = League::new(11, 2, 1).unwrap();
        league.my_club = Some(1);
        let mut save = Save::create(&dir.join("league.bbl"), &league).unwrap();
        save.set_my_club(1).unwrap();
        assert!(market(&league, 1)["offer"].is_null());
        assert!(answer(&mut save, &mut league, 1, "true").is_err());
        let found = |league: &League| {
            league.clubs[1].iter().find_map(|p| {
                let answer = shop(league, 1, *p).unwrap();
                let get = list(&answer, "offers").first()?["get"].clone();
                // An offer of a pick has no player to follow here.
                Some((*p, serde_json::from_value::<Vec<PlayerId>>(get).ok()?))
            })
        };
        let (give, get) = found(&league).expect("nobody wants any player of the club");
        for yes in [false, true] {
            league.offers.push(OfferToMe {
                day: league.day,
                offer: Offer {
                    a: 0,
                    b: 1,
                    a_gives: get.clone(),
                    b_gives: vec![give],
                    ..Offer::default()
                },
                answer: Answer::None,
            });
            let shown = market(&league, 1)["offer"].clone();
            assert_eq!(
                (&shown["club"], &shown["get"], &shown["give"]),
                (&json!(0), &json!(get), &json!([give]))
            );
            assert!(shown["advice"].as_str().unwrap().ends_with('.'));
            assert!(market(&league, 0)["offer"].is_null(), "it is not theirs");
            assert!(answer(&mut save, &mut league, 1, "1").is_err());
            answer(&mut save, &mut league, 1, &yes.to_string()).unwrap();
            assert_eq!(league.clubs[1].contains(&get[0]), yes);
            assert!(market(&league, 1)["offer"].is_null());
            assert!(answer(&mut save, &mut league, 1, "true").is_err());
            if yes {
                let paid = &market(&league, 1)["clubs"][1]["payroll"];
                assert_eq!(*paid, shown["mine"]["payroll"]);
            }
        }

        while save.advance_day(&mut league, 4).unwrap() {}
        let shown = market(&league, 1);
        assert_eq!(
            (&shown["season"], &shown["tradeOpen"]),
            (&json!(league.season + 1), &json!(true))
        );
        let (give, get) = found(&league).expect("nobody trades after the season");
        let yes = asked(&league, json!([0, [give], get]));
        assert_eq!(
            (&yes["mine"]["cut"], &yes["mine"]["signed"]),
            (&json!([]), &json!([]))
        );
        let card = json!([0, [give], get]).to_string();
        trade(&mut save, &mut league, 1, &card).unwrap();
        assert_eq!(
            market(&league, 1)["clubs"][1]["payroll"],
            yes["mine"]["payroll"]
        );
        // His first choice of the winter closes the window.
        let choice: Choice = (0, Vec::new(), false);
        choose(&mut save, &mut league, 1, &json!(choice).to_string()).unwrap();
        assert_eq!(market(&league, 1)["tradeOpen"], false);
        assert!(trade(&mut save, &mut league, 1, &card).is_err());
        assert!(shop(&league, 1, league.clubs[1][0]).is_err());
        assert!(save.verify().unwrap().faults.is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
