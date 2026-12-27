//! Errors ruled from the misplays in the log (OBR 9.12, rules-spec §10.1–10.3). The game writes
//! what each misplay cost against a clean play (`ScorerMisplay`); here it is decided whether the
//! chance was an ordinary one and whether the clean play was in time. A log with no misplays in
//! it (written before issue #331) has none of these errors.

use bb_schema::ev::{self, ErrorKind};

/// The clean play must beat the runner by this for a misplay to be an error, s [E].
pub const ERROR_MARGIN_S: f64 = 0.15;
/// The same for an out lost by a wild throw, s. MLB's scorers call a close one a hit: of 913
/// throws to first by third basemen and shortstops in 2024 that gave no out, they charged the
/// thrower on 7% when the ball beat the batter by 0.1 s, 28% at 0.2 s, 45% at 0.3 s and 66% at
/// 0.4 s (Savant First Base Receiving, with the ruling of each play).
pub const THROW_MARGIN_S: f64 = 0.30;
/// Ordinary effort: a ball on the ground comes no faster than this, m/s [E].
pub const ORDINARY_GROUND_MPS: f64 = 35.0;

#[derive(Clone, Debug, PartialEq)]
pub struct FieldingError {
    pub fielder: u16,
    pub kind: ErrorKind,
    /// When the misplay was made (a wild throw: when it was let go), s.
    pub t: f64,
    /// The runner who would have been out, and at which base (0: a catch of the batter's fly).
    pub lost_out: Option<(u16, u8)>,
    /// Runners who took bases because of it: (runner, the base he would have had, the first
    /// base he took beyond it).
    pub advanced: Vec<(u16, u8, u8)>,
}

impl FieldingError {
    pub fn helped(&self, runner: u16) -> bool {
        self.lost_out.is_some_and(|x| x.0 == runner) || self.advanced.iter().any(|x| x.0 == runner)
    }
}

/// An average man at the position makes this play with ordinary effort (OBR Definitions): he is
/// on his feet, does not have to stretch, and the ball is not hit too hard. The game's average
/// infielder holds more than 99 of 100 such balls, on the run or not, so how far the ball was
/// from him and whether he had time to stop (both in the log) decide nothing more.
fn ordinary(m: &ev::ScorerMisplay<'_>) -> bool {
    m.kind() == ErrorKind::Throwing
        || (!m.off_feet() && (m.in_flight() || m.ball_speed_mps() <= ORDINARY_GROUND_MPS))
}

/// By how much the clean play must beat the runner.
fn needed_s(m: &ev::ScorerMisplay<'_>) -> f64 {
    if m.lost_out() && m.kind() == ErrorKind::Throwing {
        THROW_MARGIN_S
    } else {
        ERROR_MARGIN_S
    }
}

/// The errors of one play, in the order they were made; one at most for each misplay (9.12(b)).
pub fn fielding_errors(play: ev::PlayRecord<'_>) -> Vec<FieldingError> {
    let misplays = play
        .events()
        .into_iter()
        .flat_map(|events| events.iter())
        .find_map(|e| e.body_as_scorer_evidence())
        .and_then(|e| e.misplays());
    let mut errors: Vec<FieldingError> = Vec::new();
    for m in misplays.into_iter().flat_map(|rows| rows.iter()) {
        if !ordinary(&m) || m.clean_margin_s() < needed_s(&m) {
            continue;
        }
        // 9.12(d)(3): a wild throw for the second out of a double play is an error only for
        // the bases it gives away. A muff of a good one is an error (9.12(d) Comment).
        if m.lost_out() && m.after_out() && m.kind() == ErrorKind::Throwing {
            continue;
        }
        let same = |e: &FieldingError| e.fielder == m.fielder() && e.t == m.t();
        let at = errors.iter().position(same).unwrap_or_else(|| {
            errors.push(FieldingError {
                fielder: m.fielder(),
                kind: m.kind(),
                t: m.t(),
                lost_out: None,
                advanced: Vec::new(),
            });
            errors.len() - 1
        });
        if !m.lost_out() {
            errors[at]
                .advanced
                .push((m.runner(), m.from_base(), m.base()));
        } else if errors[at].lost_out.is_none() {
            errors[at].lost_out = Some((m.runner(), m.base()));
        }
    }
    // One man is out once and takes a base once: the last misplay that would have cost him
    // either is the one that did (a fumble with time left to throw him out cost nothing).
    for k in (0..errors.len()).rev() {
        let (before, after) = errors.split_at_mut(k);
        let later = &after[0];
        for e in before {
            if let Some((id, _)) = later.lost_out {
                e.lost_out = e.lost_out.filter(|x| x.0 != id);
            }
            e.advanced
                .retain(|a| !later.advanced.iter().any(|b| (b.0, b.2) == (a.0, a.2)));
        }
    }
    errors.retain(|e| e.lost_out.is_some() || !e.advanced.is_empty());
    errors
}
