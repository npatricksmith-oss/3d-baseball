//! When a computer club bunts and looks for a bunt (agent-models §7, "Bunt"), and what the others
//! do when a batter turns to bunt (§3.9, §5.11).

use crate::steal::CoverRun;
use bb_agents::bunt::{Bunt, BuntKind};
use bb_rules::RulesState;

/// The log odds that an average hitter tries to bunt in a plate appearance, in the first six
/// innings of a tied game [S: these and the next numbers are one logistic fit to the plate
/// appearances of 570 games, Statcast 2025, `analysis/statcast/bunts.py`;
/// docs/calibration/2026-12-27-bunts.md].
fn spot(on: [bool; 3], outs: u8) -> Option<f64> {
    Some(match (on, outs) {
        ([true, false, false], 0) => -3.16,
        ([false, true, false], 0) => -2.67,
        ([true, true, false], 0) => -1.87,
        ([true, false, true], 0) => -3.37,
        ([true, false, true], 1) => -2.81,
        ([false, false, true], 1) => -3.62,
        ([true, false, false], 1) => -4.39,
        ([true, true, false], 1) => -4.35,
        ([false, false, false], _) => -5.0,
        _ => return None,
    })
}
/// What each m/s of bat speed above the average adds: strong hitters swing.
const PER_BAT_MPS: [f64; 2] = [-0.59, -0.43];
/// What each m/s of running speed above the average adds, to move a runner and for a hit.
const PER_RUN_MPS: [f64; 2] = [1.02, 1.36];
/// What the score adds with runners on: his club behind by three or more, behind, tied, ahead,
/// ahead by three or more, in innings 1-6 and later.
const BY_SCORE: [[f64; 5]; 2] = [
    [-1.28, -0.18, 0.0, 0.16, -0.82],
    [-1.97, -0.44, 0.73, 0.70, -0.59],
];
/// The same with nobody on, for a club behind by three or more.
const FAR_BEHIND_ALONE: [f64; 2] = [-0.49, -1.40];
/// Of the hitters who tried once, the share who try again in the same plate appearance [S].
const TRIES_AGAIN: f64 = 0.12;
/// The corner infielders come in when a bunt is at least this likely [E].
const LOOKS_FOR_BUNT: f64 = 0.10;

/// How likely the man at bat is to try a bunt in this plate appearance, and why he would.
/// `lead`: of the club at bat. `odds`: how much readier than the usual manager this one is.
/// `bat`, `run`: how much faster his bat is and he runs than the average hitter of the two
/// lineups, m/s.
pub(crate) fn chance(st: &RulesState, lead: i32, odds: f64, bat: f64, run: f64) -> (f64, BuntKind) {
    let on = st.bases.map(|b| b.is_some());
    let alone = on == [false; 3];
    let kind = if alone {
        BuntKind::ForHit
    } else {
        BuntKind::Sacrifice
    };
    let Some(base) = spot(on, st.outs) else {
        return (0.0, kind);
    };
    let (k, late) = (usize::from(alone), usize::from(st.inning > 6));
    let score = if !alone {
        BY_SCORE[late][match lead {
            ..=-3 => 0,
            -2..=-1 => 1,
            0 => 2,
            1..=2 => 3,
            _ => 4,
        }]
    } else if lead <= -3 {
        FAR_BEHIND_ALONE[late]
    } else {
        0.0
    };
    let z = base + score + PER_BAT_MPS[k] * bat + PER_RUN_MPS[k] * run;
    let o = odds * bb_math::m::exp(z);
    (o / (1.0 + o), kind)
}

/// Whether he has the bunt sign on the next pitch. `draws`: from 0 to 1, for this plate
/// appearance. The sign stays on until he has offered at a pitch, which is a strike, a foul or
/// the end; with two strikes he swings.
pub(crate) fn sign(p: f64, strikes: u8, draws: [f64; 2]) -> bool {
    draws[0] < p && (strikes == 0 || strikes == 1 && draws[1] < TRIES_AGAIN)
}

/// Whether the corner infielders come in for a bunt: they look for one.
pub(crate) fn looked_for(p: f64, kind: BuntKind) -> bool {
    kind == BuntKind::Sacrifice && p >= LOOKS_FOR_BUNT
}

const FIRST_BASEMAN: usize = 2;
const THIRD_BASEMAN: usize = 4;

/// The pitcher keeps a bunt only when he is there this much before a teammate, s: the others run
/// in toward the ball and first base, and his run takes him away from it [S: UNC baseball
/// camp notes, "Third base": the third baseman has priority over the pitcher on bunts; the time
/// D: fitted to who fielded 294 bunts, Statcast 2025].
pub(crate) const PITCHER_LEAVES_S: f64 = 0.6;

/// The first and third basemen run in as soon as they see the batter turn to bunt, each from
/// where he stands, unless he has a base to cover on the pitch.
pub(crate) fn charge(bunt: Option<&Bunt>, covers: &[Option<CoverRun>; 2]) -> [Option<CoverRun>; 2] {
    [FIRST_BASEMAN, THIRD_BASEMAN].map(|index| {
        let bunt = bunt.filter(|_| covers.iter().flatten().all(|c| c.index != index))?;
        Some(CoverRun {
            index,
            base: 4,
            go: bunt.kind.turns_at() + crate::play::IF_REACTION_S,
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_agents::bunt::BuntKind::{ForHit, Sacrifice};

    fn at(on: [bool; 3], outs: u8, inning: u8) -> RulesState {
        let mut st = crate::game::Game::new(1, false).st;
        st.bases = [0, 1, 2].map(|k| on[k].then_some(100 + k as u16));
        st.outs = outs;
        st.inning = inning;
        st
    }
    const FIRST: [bool; 3] = [true, false, false];
    const EMPTY: [bool; 3] = [false; 3];

    #[test]
    fn he_bunts_a_runner_over_with_none_out_and_not_with_two() {
        let usual = |on, outs| chance(&at(on, outs, 3), 0, 1.0, 0.0, 0.0).0;
        assert!(usual(FIRST, 0) > 2.0 * usual(FIRST, 1));
        assert_eq!(usual(FIRST, 2), 0.0);
        assert!(usual(FIRST, 0) > usual(EMPTY, 0));
        assert!((0.005..0.15).contains(&usual([true, true, false], 0)));
        assert_eq!(chance(&at(FIRST, 0, 3), 0, 1.0, 0.0, 0.0).1, Sacrifice);
        assert_eq!(chance(&at(EMPTY, 0, 3), 0, 1.0, 0.0, 0.0).1, ForHit);
    }

    #[test]
    fn weak_and_fast_hitters_bunt_and_strong_ones_swing() {
        for on in [FIRST, EMPTY] {
            let of = |bat, run| chance(&at(on, 0, 3), 0, 1.0, bat, run).0;
            assert!(of(2.0, 0.0) < 0.6 * of(0.0, 0.0));
            assert!(of(-2.0, 0.0) > 1.5 * of(0.0, 0.0));
            assert!(of(0.0, 0.7) > 1.5 * of(0.0, 0.0));
        }
    }

    #[test]
    fn a_club_bunts_for_one_run_late_and_not_when_it_needs_many() {
        let of = |inning, lead| chance(&at(FIRST, 0, inning), lead, 1.0, 0.0, 0.0).0;
        assert!(of(8, 0) > 1.5 * of(3, 0));
        assert!(of(8, -4) < 0.3 * of(8, 0));
        let ready = chance(&at(FIRST, 0, 3), 0, 2.5, 0.0, 0.0).0;
        assert!(ready > 1.5 * of(3, 0));
    }

    #[test]
    fn the_sign_stays_on_until_he_has_offered_and_never_with_two_strikes() {
        assert!(sign(0.1, 0, [0.05, 0.9]));
        assert!(!sign(0.1, 0, [0.2, 0.0]));
        assert!(!sign(0.1, 1, [0.05, 0.9]));
        assert!(sign(0.1, 1, [0.05, 0.05]));
        assert!(!sign(1.0, 2, [0.0, 0.0]));
    }
}
