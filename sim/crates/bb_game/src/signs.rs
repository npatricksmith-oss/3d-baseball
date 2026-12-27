//! The signs a club's own manager gives before each pitch (agent-models §7, #776), through the
//! same instructions a person has (`crate::orders`, `crate::tactics`). He reads the score, the
//! inning, the bases, the count and his players. Only a manager with [`crate::style::Habits::signs`] gives any,
//! so exhibitions and farm games have only the bunt.
//!
//! **At bat**
//! 1. **Hold.** Nobody steals when one run changes little ([`one_run_is_little`]): far behind, or
//!    far ahead late. Behind by three or more in the ninth the other club lets a runner on first
//!    have second; most managers still keep him there ([`KEEPS_FREE_BASE`]).
//! 2. **Take.** With a runner going and fewer than two strikes, the batter lets some pitches go by
//!    so that the runner has his chance ([`TAKES_FOR_RUNNER`]).
//! 3. **Hit and run.** One man on, on first, fewer than two out, a close game, a count on which the
//!    pitcher wants a strike, and a batter who nearly always meets the ball. Few managers do it.
//!
//! 4. **Bunt.** A weak or fast hitter moves a runner over with none out, or bunts for a hit, as
//!    often as big leaguers do ([`crate::bunt`]). Every club's computer does this one.
//!
//! **In the field**
//! 5. **Pitch around** a batter whose bat is clearly faster than the next one's, with first base
//!    open and a runner in scoring position.
//! 6. **No doubles.** Late with a lead of one, the outfield plays deep against the tying run.
//!
//! The big leagues' numbers (Retrosheet 2024) and what these rules give are in
//! docs/calibration/2026-12-26-manager-signs.md.

use crate::game::Game;
use crate::manager::lead;
use crate::orders::StealSign;
use crate::running::{choice, fid};
use crate::tactics::{Batting, Outfield, Pitching};
use bb_agents::bunt::BuntKind;
use bb_agents::running::OnThePitch;

/// The share of plate appearances in which a runner is kept on first although the other club
/// would let him go [D: fitted to Retrosheet 2024: 157 free bases in 1,018 such plate
/// appearances].
const KEEPS_FREE_BASE: f64 = 0.8;
/// The share of pitches with a runner going, before two strikes, that the batter is told to take
/// [D: Retrosheet 2024; batters swung at 25%, 41% and 31% of them at 0-0, 0-1 and 1-0, and at
/// 34%, 53% and 43% when the same runner stayed].
const TAKES_FOR_RUNNER: f64 = 0.25;
/// How much faster still a batter's bat must be before he is pitched around with fewer than two
/// out, m/s [D: 2024's extra walks are about half as many there].
const AROUND_FEWER_OUTS_MPS: f64 = 0.4;

/// `BatControl` of an average hitter, m (`bb_league::attr`): smaller is better.
const AVERAGE_BAT_CONTROL_M: f64 = 0.012;

// Which question a draw answers. Below 100 are other choices made with `Purpose::AgentPolicy`.
const KEEP_DRAW: u32 = 120;
const TAKE_DRAW: u32 = 121;
const BUNT_DRAW: u32 = 122;

/// Both managers' signs for the next pitch.
pub(crate) fn give(g: &mut Game) {
    if g.finished() {
        return;
    }
    let batting = g.st.half.batting();
    let fielding = 1 - batting;
    if !g.person[batting] {
        g.board.sides[batting].batting = Batting::Normal;
        g.signs[batting] = StealSign::Free;
        let (sign, swing) = match bunt(g, batting) {
            // The runners wait for the ball on the ground.
            Some(kind) => (StealSign::Hold, kind),
            None if g.habits[batting].signs => at_bat(g, batting),
            None => (StealSign::Free, Batting::Normal),
        };
        g.signs[batting] = sign;
        g.board.sides[batting].batting = swing;
    }
    if !g.person[fielding] && g.habits[fielding].signs {
        g.board.sides[fielding].pitching = pitching(g, fielding);
        g.board.sides[fielding].field.outfield = outfield(g, fielding);
    }
}

/// How likely the man at bat is to bunt, and what for.
pub(crate) fn bunt_chance(g: &Game, side: usize) -> (f64, BuntKind) {
    let speeds = |side: usize, slot: usize| {
        let bat = g.mus[g.mu_ix[side][slot]].batter.bat_speed;
        [bat, g.runner_speed.speed(g.st.lineup[side][slot])]
    };
    let own = speeds(side, g.st.next_up[side]);
    let sum = (0..18)
        .map(|i| speeds(i / 9, i % 9))
        .fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
    let [bat, run] = [0, 1].map(|i| own[i] - sum[i] / 18.0);
    crate::bunt::chance(&g.st, lead(g, side), g.habits[side].bunt_odds, bat, run)
}

fn bunt(g: &Game, side: usize) -> Option<Batting> {
    let (p, kind) = bunt_chance(g, side);
    // The same answer for the whole plate appearance.
    let half = u32::from(g.st.inning) * 2 + side as u32;
    let draws = [BUNT_DRAW, BUNT_DRAW + 1].map(|sub| choice(g.seed, half, g.st.batter, sub));
    crate::bunt::sign(p, g.st.strikes, draws).then_some(match kind {
        BuntKind::Sacrifice => Batting::Sacrifice,
        BuntKind::ForHit => Batting::BuntForHit,
    })
}

/// With this lead the run of a man who steals hardly changes who wins. In 2024 runners all but
/// stopped trying in these spots.
fn one_run_is_little(inning: u8, lead: i32) -> bool {
    match inning {
        0..=3 => false,
        4..=6 => lead <= -4,
        7..=8 => lead <= -3 || lead >= 5,
        _ => lead <= -2 || lead >= 5,
    }
}

fn at_bat(g: &Game, side: usize) -> (StealSign, Batting) {
    let free = (StealSign::Free, Batting::Normal);
    if g.cannot_steal(side).is_some() {
        return free;
    }
    let ld = lead(g, side);
    let plan = g.plan();
    if one_run_is_little(g.st.inning, ld) {
        // The same answer for the whole plate appearance.
        let at_bat = u32::from(g.st.inning) << 8 | g.st.next_up[side] as u32;
        let goes = plan.indifferent && draw(g, side, at_bat, KEEP_DRAW) >= KEEPS_FREE_BASE;
        return if goes {
            free
        } else {
            (StealSign::Hold, Batting::Normal)
        };
    }
    let going = plan.going[1..3].contains(&OnThePitch::Go);
    if going {
        let takes = g.st.strikes < 2 && draw(g, side, g.play, TAKE_DRAW) < TAKES_FOR_RUNNER;
        let swing = if takes {
            Batting::Take
        } else {
            Batting::Normal
        };
        return (StealSign::Free, swing);
    }
    if hit_and_run(g, side, ld) {
        return (StealSign::HitAndRun, Batting::Normal);
    }
    free
}

fn hit_and_run(g: &Game, side: usize, lead: i32) -> bool {
    let Some(contact) = g.habits[side].hit_and_run else {
        return false;
    };
    let [first, second, third] = g.st.bases.map(|b| b.is_some());
    // The pitcher wants a strike and does not waste a pitch.
    let count = matches!((g.st.balls, g.st.strikes), (1, 0) | (1, 1) | (2, 1));
    let up = &g.mus[g.mu_ix[side][g.st.next_up[side]]].batter;
    first
        && !second
        && !third
        && g.st.outs < 2
        && count
        && (-2..=3).contains(&lead)
        && up.bat_control * contact <= AVERAGE_BAT_CONTROL_M
}

fn pitching(g: &Game, side: usize) -> Pitching {
    let Some(edge) = g.habits[side].around_edge_mps else {
        return Pitching::Normal;
    };
    let [first, second, third] = g.st.bases.map(|b| b.is_some());
    if first || !(second || third) {
        return Pitching::Normal;
    }
    let needed = if g.st.outs == 2 {
        edge
    } else {
        edge + AROUND_FEWER_OUTS_MPS
    };
    let batting = 1 - side;
    let up = g.st.next_up[batting];
    let bat = |slot: usize| g.mus[g.mu_ix[batting][slot % 9]].batter.bat_speed;
    if bat(up) - bat(up + 1) >= needed {
        Pitching::Around
    } else {
        Pitching::Normal
    }
}

fn outfield(g: &Game, side: usize) -> Outfield {
    let late = g.habits[side]
        .deep_from
        .is_some_and(|from| g.st.inning >= from);
    // The tying run is at bat, or on first with two out: a double would score him or put him
    // where a single does.
    let [first, second, third] = g.st.bases.map(|b| b.is_some());
    let tying = !second && !third && (!first || g.st.outs == 2);
    if late && lead(g, side) == 1 && tying {
        Outfield::Deep
    } else {
        Outfield::Normal
    }
}

fn draw(g: &Game, side: usize, when: u32, what: u32) -> f64 {
    choice(g.seed, when, fid(side, 0), what)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::running::Action;
    use crate::spec::average_spec;
    use crate::style::Style;
    use crate::tactics::{Infield, Tactics};

    /// A game that waits for a pitch in the top of `inning`: the side at bat leads by `lead`.
    fn at(style: Option<Style>, inning: u8, outs: u8, on: [bool; 3], lead: i32) -> Game {
        let mut spec = average_spec(5);
        spec.teams.iter_mut().for_each(|t| t.manager = style);
        let mut g = Game::from_spec(5, false, &spec).unwrap();
        g.st.inning = inning;
        g.st.outs = outs;
        for runs in &mut g.st.runs_by_inning {
            runs.resize(inning as usize, 0);
        }
        g.st.runs_by_inning[usize::from(lead < 0)][0] = lead.unsigned_abs() as u8;
        g.st.bases = [6, 7, 8].map(|slot| Some(g.st.lineup[0][slot]));
        for (base, on) in on.into_iter().enumerate() {
            if !on {
                g.st.bases[base] = None;
            }
        }
        g
    }

    /// The hitter at `slot` of the order, counted from the man at bat.
    fn hitter(g: &mut Game, slot: usize) -> &mut bb_agents::swing::BatterAttrs {
        let i = g.mu_ix[0][(g.st.next_up[0] + slot) % 9];
        &mut g.mus[i].batter
    }

    const FIRST: [bool; 3] = [true, false, false];
    const SECOND: [bool; 3] = [false, true, false];

    #[test]
    fn runners_stay_when_one_run_is_little() {
        let sign = |inning, lead| {
            let mut g = at(Some(Style::Balanced), inning, 1, FIRST, lead);
            give(&mut g);
            g.steal_sign(0)
        };
        for (inning, lead) in [(5, -4), (7, -3), (8, 6), (9, -2), (9, 5)] {
            assert_eq!(sign(inning, lead), StealSign::Hold, "{inning} {lead}");
        }
        for (inning, lead) in [(1, -4), (5, -3), (5, 6), (8, -2), (8, 4), (9, -1), (9, 0)] {
            assert_eq!(sign(inning, lead), StealSign::Free, "{inning} {lead}");
        }
        // The other club gives second away: most runners stay, some go.
        let mut goes = 0;
        for seed in 0..200 {
            let mut g = at(Some(Style::Balanced), 9, 1, FIRST, -4);
            g.seed = seed;
            give(&mut g);
            goes += usize::from(g.steal_sign(0) == StealSign::Free);
        }
        assert!((20..70).contains(&goes), "{goes}");
    }

    #[test]
    fn the_hit_and_run_needs_the_right_spot_and_hitter() {
        let sign = |style, count: (u8, u8), outs, on, lead, contact: f64| {
            let mut g = at(Some(style), 4, outs, on, lead);
            (g.st.balls, g.st.strikes) = count;
            hitter(&mut g, 0).bat_control = AVERAGE_BAT_CONTROL_M / contact;
            // The runner is slow and does not go by himself.
            g.runner_speed = crate::game::RunnerSpeeds::Of(|_| 7.0);
            give(&mut g);
            g.steal_sign(0)
        };
        let good = StealSign::HitAndRun;
        assert_eq!(sign(Style::OldSchool, (1, 0), 1, FIRST, 0, 2.0), good);
        assert_eq!(sign(Style::OldSchool, (2, 1), 0, FIRST, -2, 2.0), good);
        for (style, count, outs, on, lead, contact) in [
            (Style::Balanced, (1, 0), 1, FIRST, 0, 2.0),
            (Style::OldSchool, (0, 0), 1, FIRST, 0, 2.0),
            (Style::OldSchool, (1, 2), 1, FIRST, 0, 2.0),
            (Style::OldSchool, (1, 0), 2, FIRST, 0, 2.0),
            (Style::OldSchool, (1, 0), 1, SECOND, 0, 2.0),
            (Style::OldSchool, (1, 0), 1, [true, true, false], 0, 2.0),
            (Style::OldSchool, (1, 0), 1, [true, false, true], 0, 2.0),
            (Style::OldSchool, (1, 0), 1, FIRST, 6, 2.0),
            (Style::OldSchool, (1, 0), 1, FIRST, 0, 1.0),
        ] {
            let got = sign(style, count, outs, on, lead, contact);
            assert_eq!(
                got,
                StealSign::Free,
                "{style:?} {count:?} {outs} {on:?} {lead} {contact}"
            );
        }
    }

    #[test]
    fn a_dangerous_hitter_is_pitched_around_with_first_base_open() {
        let pitching = |style, outs, on, edge: f64| {
            let mut g = at(Some(style), 3, outs, on, 0);
            hitter(&mut g, 0).bat_speed = 32.0 + edge;
            hitter(&mut g, 1).bat_speed = 32.0;
            give(&mut g);
            g.tactics(1).pitching
        };
        let around = Pitching::Around;
        assert_eq!(pitching(Style::Balanced, 2, SECOND, 2.0), around);
        assert_eq!(
            pitching(Style::Balanced, 1, [false, true, true], 3.0),
            around
        );
        assert_eq!(pitching(Style::OldSchool, 2, SECOND, 1.5), around);
        for (style, outs, on, edge) in [
            (Style::Balanced, 2, SECOND, 1.5),
            (Style::Balanced, 1, SECOND, 2.0),
            (Style::Balanced, 2, [true, true, false], 3.0),
            (Style::Balanced, 2, [false; 3], 3.0),
            (Style::ByNumbers, 2, SECOND, 2.0),
        ] {
            let got = pitching(style, outs, on, edge);
            assert_eq!(got, Pitching::Normal, "{style:?} {outs} {on:?} {edge}");
        }
    }

    #[test]
    fn the_outfield_plays_deep_against_the_tying_run() {
        let stands = |style, inning, outs, on, lead| {
            let mut g = at(Some(style), inning, outs, on, lead);
            give(&mut g);
            g.tactics(1).field.outfield
        };
        let nobody = [false; 3];
        assert_eq!(stands(Style::Balanced, 9, 0, nobody, -1), Outfield::Deep);
        assert_eq!(stands(Style::Balanced, 9, 2, FIRST, -1), Outfield::Deep);
        assert_eq!(stands(Style::OldSchool, 8, 0, nobody, -1), Outfield::Deep);
        for (style, inning, outs, on, lead) in [
            (Style::Balanced, 8, 0, nobody, -1),
            (Style::Balanced, 9, 0, nobody, -2),
            (Style::Balanced, 9, 0, nobody, 0),
            (Style::Balanced, 9, 1, SECOND, -1),
            (Style::ByNumbers, 9, 0, nobody, -1),
        ] {
            let got = stands(style, inning, outs, on, lead);
            assert_eq!(
                got,
                Outfield::Normal,
                "{style:?} {inning} {outs} {on:?} {lead}"
            );
        }
    }

    /// Whole games: only clubs' managers give signs, a person's players get none from the
    /// computer, and a batter told to take does not swing.
    #[test]
    fn signs_are_given_only_by_a_clubs_own_manager() {
        let mut spec = average_spec(11);
        for team in &mut spec.teams {
            team.manager = Some(Style::OldSchool);
            for (i, p) in team.fielders.iter_mut().enumerate() {
                p.batter.bat_speed += if i % 2 == 0 { 2.0 } else { -2.0 };
                p.run_speed += if i % 3 == 0 { 0.8 } else { 0.0 };
            }
        }
        let quiet = |g: &Game, side| {
            g.steal_sign(side) == StealSign::Free && g.tactics(side) == Tactics::default()
        };
        let (mut around, mut takes, mut holds) = (0, 0, 0);
        for seed in 0..40 {
            if seed >= 2 && around > 0 && takes > 0 && holds > 0 {
                break;
            }
            let mut g = Game::from_spec(seed, false, &spec).unwrap();
            g.person_manages(1);
            while !g.finished() {
                g.managers_call();
                assert!(quiet(&g, 1), "a person's club");
                let batting = g.st.half.batting();
                around += usize::from(g.tactics(0).pitching == Pitching::Around);
                holds += usize::from(g.steal_sign(0) == StealSign::Hold);
                let told = batting == 0 && g.tactics(0).batting == Batting::Take;
                if let Some(Action::Pitch(p)) = g.step_action() {
                    takes += usize::from(told);
                    assert!(!(told && p.record.swung));
                }
            }
        }
        assert!(
            around > 0 && takes > 0 && holds > 0,
            "{around} {takes} {holds}"
        );

        spec.teams.iter_mut().for_each(|t| t.manager = None);
        let mut g = Game::from_spec(3, false, &spec).unwrap();
        // Every club brings its infield in for a runner on third (`manager` rule 7).
        let no_sign = |g: &Game, side| {
            let mut told = g.tactics(side);
            told.field.infield = Infield::Auto;
            g.steal_sign(side) == StealSign::Free && told == Tactics::default()
        };
        while !g.finished() {
            g.managers_call();
            assert!(no_sign(&g, 0) && no_sign(&g, 1), "no club's manager");
            g.step_action();
        }
    }

    #[test]
    fn a_person_who_takes_over_finds_no_sign_on() {
        let mut g = at(Some(Style::Balanced), 9, 1, FIRST, -2);
        g.managers_call();
        assert_eq!(g.steal_sign(0), StealSign::Hold);
        g.person_manages(0);
        assert_eq!(g.steal_sign(0), StealSign::Free);
        // Nor his outfield where the computer put it.
        let mut g = at(Some(Style::Balanced), 9, 0, [false; 3], -1);
        g.managers_call();
        assert_eq!(g.tactics(1).field.outfield, Outfield::Deep);
        g.person_manages(1);
        assert_eq!(g.tactics(1).field.outfield, Outfield::Normal);
    }
}
