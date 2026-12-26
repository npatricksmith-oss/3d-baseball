//! Extra bases taken and outs made on the bases (stats-engine-spec §2.1, §3.1), read from one
//! play's record.
//!
//! The counts follow Baseball-Reference's baserunning table [S: baseball-reference.com,
//! "Baserunning/Misc"]:
//!
//! - **A chance** for an extra base: a runner on first when a single is hit, a runner on second
//!   when a single is hit, a runner on first when a double is hit. **Taken** when he gets
//!   further than the hit carries him: third, home and home.
//! - **An out on the bases**: a runner put out on a ball in play by neither a force nor the
//!   out the batter himself makes. Thrown out on a hit, trying to go on after a caught fly,
//!   doubled off, tagged on a ground ball that did not force him, and the batter out
//!   after he was safe at first. Pickoffs and caught stealing are counted elsewhere. (Counted this way from
//!   Retrosheet's 2024 plays: 1,280 and 58 more on balls in the dirt, which the game does not
//!   have yet. Baseball-Reference has 1,302.)

use crate::rates::{EV_OOB, EV_XB, state};
use crate::scorer::{Outcome, PlayRuling};
use bb_schema::ev::{self, OutKind};
use std::collections::BTreeMap;

/// What one runner did on one play.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    pub runner: u16,
    /// His base before the play (0: the batter), and the bases of the hit (0: no hit).
    pub start: u8,
    pub hit: u8,
    /// The base he was on at the end (4: he scored; `None`: he was out).
    pub end: Option<u8>,
    pub chance: bool,
    pub taken: bool,
    pub out: bool,
    /// The change of state he made, against stopping at the last base that was his without a
    /// risk: event, state before, state after (`None`: the third out), runs.
    pub step: Option<(usize, usize, Option<usize>, u32)>,
}

/// Where a man was when the play ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    On(u8),
    Home,
    Out,
}

/// `on`: the runners before the play and their bases. `outs`: the outs before it.
pub fn read(
    play: ev::PlayRecord<'_>,
    ruling: &PlayRuling,
    on: &BTreeMap<u16, u8>,
    outs: u32,
) -> Vec<Ran> {
    let Some(events) = play.events() else {
        return Vec::new();
    };
    let hit = match ruling.outcome {
        Outcome::Hit(4) | Outcome::Walk | Outcome::HitByPitch | Outcome::Strikeout => {
            return Vec::new();
        }
        Outcome::Hit(bases) => bases,
        _ => 0,
    };
    let mut ends: BTreeMap<u16, End> = on.iter().map(|(id, base)| (*id, End::On(*base))).collect();
    let mut put_out: Vec<(u16, OutKind)> = Vec::new();
    let mut walk_off = false;
    for e in events.iter() {
        if let Some(a) = e.body_as_runner_advanced() {
            if (1..=3).contains(&a.to_base()) {
                ends.insert(a.runner(), End::On(a.to_base()));
            }
        } else if let Some(s) = e.body_as_run_scored() {
            ends.insert(s.runner(), End::Home);
        } else if let Some(o) = e.body_as_runner_out() {
            ends.insert(o.runner(), End::Out);
            put_out.push((o.runner(), o.kind()));
        } else if let Some(g) = e.body_as_game_ended() {
            walk_off = g.reason() == ev::GameEndReason::WalkOff;
        }
    }
    let outs_after = outs + put_out.len() as u32;
    // The bases as the play left them, without one man.
    let others = |id: u16| {
        ends.iter()
            .filter(|(who, _)| **who != id)
            .fold(0u8, |bases, (_, end)| match end {
                End::On(base) => bases | 1 << (base - 1),
                _ => bases,
            })
    };
    let risked = |(id, kind): (u16, OutKind)| {
        if id == ruling.batter {
            // He was safe at first by a hit, an error or a fielder's choice, and went on.
            ruling.outcome.reached_first()
        } else {
            // The second leg of a double play on the ground can be a tag on a man who was
            // forced when the ball was hit.
            kind != OutKind::Force && !ruling.ground_double_play
        }
    };
    let mut ran = Vec::new();
    for (&id, &end) in &ends {
        let start = on.get(&id).copied().unwrap_or(0);
        // The last base that is his without a risk. The batter who reached without a hit has first.
        let stop = if start + hit == 0 { 1 } else { start + hit };
        let chance = matches!((start, hit), (1, 1) | (2, 1) | (1, 2))
            // When the winning run scores, the men behind it have nothing to run for.
            && (!walk_off || end == End::Home);
        let taken = chance
            && match end {
                End::On(base) => base > stop,
                End::Home => true,
                End::Out => false,
            };
        let out = put_out.iter().any(|o| o.0 == id && risked(*o));
        if !(chance || out) {
            continue;
        }
        let rest = others(id);
        // With another man on the base he could have stopped at, there is no such state.
        let free = (1..=3).contains(&stop) && rest & (1 << (stop - 1)) == 0;
        let at = |base: u8| rest | 1 << (base - 1);
        let step = match end {
            _ if !free => None,
            End::On(base) if taken && outs_after < 3 => Some((
                EV_XB,
                state(outs_after, at(stop)),
                Some(state(outs_after, at(base))),
                0,
            )),
            End::Home if taken && outs_after < 3 => Some((
                EV_XB,
                state(outs_after, at(stop)),
                Some(state(outs_after, rest)),
                1,
            )),
            End::Out if out => Some((
                EV_OOB,
                state(outs_after - 1, at(stop)),
                (outs_after < 3).then(|| state(outs_after, rest)),
                0,
            )),
            _ => None,
        };
        let end = match end {
            End::On(base) => Some(base),
            End::Home => Some(4),
            End::Out => None,
        };
        ran.push(Ran {
            runner: id,
            start,
            hit,
            end,
            chance,
            taken,
            out,
            step,
        });
    }
    ran
}
