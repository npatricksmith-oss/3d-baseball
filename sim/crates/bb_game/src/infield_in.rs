//! When a computer manager brings his infield in with a runner on third and fewer than two out
//! (agent-models §7, `manager` rule 7; docs/calibration/2026-12-26-infield-in.md).
//!
//! The shares are the big leagues' of 2023 and 2024: Statcast calls such an infield "Strategic"
//! (`analysis/statcast/infield_in.py`, 12,696 balls in play).

use crate::tactics::Infield;
use bb_rules::RulesState;

/// How often the infield is in with one out and second base empty, percent, by the lead of the
/// club in the field (behind by 2 or more, behind by 1, tied, ahead by 1, ahead by 2) in innings
/// 1-3, 4-6 and later [S]. Further ahead it stays back: a run is worth less than an out.
const FIRST_OPEN: [[f64; 5]; 3] = [
    [95.0, 88.0, 79.0, 69.0, 30.0],
    [97.0, 96.0, 93.0, 86.0, 22.0],
    [95.0, 99.0, 99.0, 93.0, 15.0],
];
/// The same with a runner on first, when a double play is there to be had.
const FIRST_TAKEN: [[f64; 5]; 3] = [
    [4.0, 3.0, 2.0, 3.0, 1.0],
    [13.0, 9.0, 6.0, 4.0, 1.0],
    [23.0, 45.0, 56.0, 23.0, 1.0],
];
/// What none out does to the odds, with first base open and taken [S].
const NONE_OUT: [f64; 2] = [0.55, 3.4];
/// What a runner on second does to the odds when first is open [S].
const SECOND_TOO: f64 = 0.19;
/// Of the infields that are in, the share with the middle men in as well as the corners [S].
const MIDDLE_IN: f64 = 0.65;

/// Where the infield stands. `lead`: of the club in the field. `odds`: how much readier than the
/// usual manager this one is. `draw`: from 0 to 1, for this plate appearance.
pub(crate) fn call(st: &RulesState, lead: i32, odds: f64, draw: f64) -> Infield {
    let [first, second, third] = st.bases.map(|b| b.is_some());
    if !third || st.outs >= 2 || lead > 2 {
        return Infield::Auto;
    }
    let inning = match st.inning {
        ..=3 => 0,
        4..=6 => 1,
        _ => 2,
    };
    let table = if first { FIRST_TAKEN } else { FIRST_OPEN };
    let share = table[inning][(lead + 2).max(0) as usize] / 100.0;
    let mut o = odds * share / (1.0 - share);
    if st.outs == 0 {
        o *= NONE_OUT[usize::from(first)];
    }
    if second && !first {
        o *= SECOND_TOO;
    }
    let p = o / (1.0 + o);
    if draw < p * MIDDLE_IN {
        Infield::In
    } else if draw < p {
        Infield::Corners
    } else {
        Infield::Auto
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;

    fn share(outs: u8, inning: u8, on: [bool; 3], lead: i32, odds: f64) -> f64 {
        let mut st = Game::new(1, false).st.clone();
        st.outs = outs;
        st.inning = inning;
        st.bases = [0, 1, 2].map(|b| on[b].then(|| st.lineup[0][5 + b]));
        let n = 2000;
        let stays =
            |i: &i32| call(&st, lead, odds, (f64::from(*i) + 0.5) / f64::from(n)) == Infield::Auto;
        1.0 - (0..n).filter(stays).count() as f64 / f64::from(n)
    }

    #[test]
    fn it_comes_in_as_often_as_big_league_infields_do() {
        let third = [false, false, true];
        // A close game with first base open: nearly always, and more so late.
        assert!((share(1, 2, third, 0, 1.0) - 0.79).abs() < 0.01);
        assert!((share(1, 8, third, 0, 1.0) - 0.99).abs() < 0.01);
        // The double play is worth more early on, and a big lead makes the run cheap.
        assert!(share(1, 2, [true, false, true], 0, 1.0) < 0.05);
        assert!(share(1, 8, [true, false, true], 0, 1.0) > 0.4);
        assert_eq!(share(1, 8, third, 3, 1.0), 0.0);
        // Never without a runner on third or with two out.
        assert_eq!(share(2, 8, third, 0, 1.0), 0.0);
        assert_eq!(share(1, 8, [true, true, false], 0, 1.0), 0.0);
        // Managers differ.
        assert!(share(1, 2, third, 0, 0.4) < 0.65 && share(1, 2, third, 0, 2.5) > 0.88);
    }
}
