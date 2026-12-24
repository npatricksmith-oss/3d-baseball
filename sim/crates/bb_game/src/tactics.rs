//! What a manager tells his players to try (PLAN §10.1; agent-models §7): how to pitch to a
//! batter, when to swing, where the fielders stand, how boldly to run, and a throw to a base.
//!
//! An instruction changes what a player tries to do, never the physics. With none given every
//! player does what he does by himself, so a game without a person's orders does not change.
//! The other club is not told: a batter who is pitched around does not know it.

use crate::game::Game;
use bb_agents::running::AdvanceParams;
use bb_math::Vec3;
use bb_observe::{Count, Hand};

/// How to pitch to this batter.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Pitching {
    #[default]
    Normal,
    /// At every count he throws as many strikes as at 3-2, aimed toward the middle.
    Attack,
    /// At every count he throws as few strikes as at 0-2.
    Around,
}

impl Pitching {
    /// The count whose share of strikes he throws. His two habits are his own at that count
    /// (`pa::zone_target`), so neither needs a new number.
    pub(crate) fn strikes_as_at(self, count: Count) -> Count {
        match self {
            Pitching::Normal => count,
            Pitching::Attack => Count {
                balls: 3,
                strikes: 2,
            },
            Pitching::Around => Count {
                balls: 0,
                strikes: 2,
            },
        }
    }

    /// Whether he aims toward the middle of the zone rather than its edges.
    pub(crate) fn aims_central(self, count: Count) -> bool {
        match self {
            Pitching::Normal => bb_agents::batter::count_group(count) == 2,
            Pitching::Attack => true,
            Pitching::Around => false,
        }
    }
}

/// What this batter tries to do.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Batting {
    #[default]
    Normal,
    /// He takes the next pitch.
    Take,
    /// He swings only at a pitch clearly worth it.
    Patient,
    /// He swings at close pitches so as not to strike out looking.
    Protect,
}

/// Runs of expected value a swing must be worth beyond a take (agent-models §3.5) [E].
const SWING_EDGE_RUNS: f64 = 0.02;

/// What the batter was told for one pitch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwingCall {
    #[default]
    Free,
    Never,
    Patient,
    Protect,
    /// The hit-and-run: he swings at whatever comes, to protect the runner.
    Always,
}

impl SwingCall {
    pub(crate) fn threshold(self) -> f64 {
        match self {
            SwingCall::Patient => SWING_EDGE_RUNS,
            SwingCall::Protect => -SWING_EDGE_RUNS,
            _ => 0.0,
        }
    }
}

/// What the battery's and the batter's managers want on one pitch.
#[derive(Clone, Copy, Debug, Default)]
pub struct PitchCall {
    pub pitching: Pitching,
    pub swing: SwingCall,
}

/// Where the infield stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Infield {
    /// By the batter's side, the runners and the outs, as every club does by itself.
    #[default]
    Auto,
    /// Everyone on the edge of the infield grass, to throw a runner out at home.
    In,
    /// The first and third basemen only.
    Corners,
    /// The first and third basemen near the foul lines, against a double.
    Lines,
    /// Three men on the side the batter pulls to (allowed here, PLAN D16).
    Shift,
}

/// How deep the outfield stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outfield {
    #[default]
    Normal,
    Shallow,
    /// "No doubles".
    Deep,
}

/// Where the fielders were told to stand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldCall {
    pub infield: Infield,
    pub outfield: Outfield,
}

/// The three-man shift, `(depth_ft, angle_deg)` for `(1B, 2B, 3B, SS)` as in
/// `play::SAVANT_INFIELD_RHB_STANDARD`. Source: Baseball Savant Fielder Positioning,
/// `season=2022` (the last with no limit on where infielders stand), `firstBase=0&shift=1`
/// ("Shaded: Yes": three infielders on one side of second), `attempts=1`, PA-weighted means of
/// `avg_norm_start_pos_x/y`: 25,248 PA against left-handed batters and 14,601 against
/// right-handed ones. 2018 agrees within 3 ft and 3°.
pub const SAVANT_SHIFT_LHB: [(f64, f64); 4] =
    [(124.0, 39.2), (165.6, 24.4), (133.9, -9.0), (151.1, 4.3)];
pub const SAVANT_SHIFT_RHB: [(f64, f64); 4] =
    [(111.8, 27.7), (154.4, -6.1), (121.1, -38.2), (146.4, -23.2)];

/// How far inside the base paths a drawn-in infielder stands, m [E]: on the edge of the infield
/// grass. No measured depth is published (docs/calibration/2026-11-14-infield-alignment.md §1).
const GRASS_EDGE_M: f64 = 1.0;
/// How far from the foul line a man who guards it stands, m [E].
const GUARD_LINE_M: f64 = 2.0;
/// How much shallower or deeper than usual the outfield stands when told to, ft [E]. Regular
/// outfielders' own average depths differ by about 10 ft either way (Savant 2024).
const OUTFIELD_MOVE_FT: f64 = 20.0;

impl FieldCall {
    /// The spots this call gives in place of the usual `home` (`play::home_positions_for`).
    /// `holds_first`: the first baseman plays by the bag for a runner, and stays there.
    pub(crate) fn place(self, home: &mut [Vec3; 9], bats: Hand, holds_first: bool) {
        let on_grass = |p: Vec3| {
            // The base paths from first and third to second: |x| + y = 2 × 90 ft / √2.
            let path = 27.432 * core::f64::consts::SQRT_2;
            let r = p.norm();
            p * ((path * r / (p.x.abs() + p.y) - GRASS_EDGE_M) / r).min(1.0)
        };
        let by_line = |p: Vec3| {
            let r = p.norm();
            let a = core::f64::consts::FRAC_PI_4 - GUARD_LINE_M / r;
            Vec3::new(r * a.sin() * p.x.signum(), r * a.cos(), 0.0)
        };
        let first = if holds_first { 3 } else { 2 };
        match self.infield {
            Infield::Auto => {}
            Infield::In => home[first..6].iter_mut().for_each(|p| *p = on_grass(*p)),
            Infield::Corners => {
                home[4] = on_grass(home[4]);
                if !holds_first {
                    home[2] = on_grass(home[2]);
                }
            }
            Infield::Lines => {
                home[4] = by_line(home[4]);
                if !holds_first {
                    home[2] = by_line(home[2]);
                }
            }
            Infield::Shift => {
                let spots = match bats {
                    Hand::Left => SAVANT_SHIFT_LHB,
                    Hand::Right => SAVANT_SHIFT_RHB,
                };
                for i in first..6 {
                    home[i] = crate::play::polar_m(spots[i - 2].0, spots[i - 2].1);
                }
            }
        }
        let back = match self.outfield {
            Outfield::Normal => return,
            Outfield::Shallow => -OUTFIELD_MOVE_FT * 0.3048,
            Outfield::Deep => OUTFIELD_MOVE_FT * 0.3048,
        };
        for p in &mut home[6..] {
            *p = *p * (1.0 + back / p.norm());
        }
    }
}

/// How boldly the base coaches send the runners on a batted ball.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Running {
    #[default]
    Normal,
    /// Only on a race they are surer of.
    Careful,
    /// On a closer race too.
    Bold,
}

/// How much caution, in spreads of doubt about the race, the bold or careful sign moves [E].
/// First to third, that is the step from 0.5 to 0.0, where the runners it added were safe 82%
/// of the time (docs/calibration/2026-12-23-first-to-third-caution.md).
const BOLD_Z: f64 = 0.5;

impl Running {
    pub(crate) fn advance(self, p: AdvanceParams) -> AdvanceParams {
        let z = match self {
            Running::Normal => return p,
            Running::Careful => BOLD_Z,
            Running::Bold => -BOLD_Z,
        };
        AdvanceParams {
            caution_z: p.caution_z + z,
            send_two_out_z: p.send_two_out_z + z,
            first_to_third_z: p.first_to_third_z + z,
            ..p
        }
    }
}

/// One side's standing instructions.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tactics {
    /// Until the plate appearance ends.
    pub pitching: Pitching,
    /// Until the plate appearance ends. [`Batting::Take`] is for one pitch.
    pub batting: Batting,
    /// Until the half-inning ends.
    pub field: FieldCall,
    /// Until it changes.
    pub running: Running,
}

/// The tactics of both sides and the plate appearance they were last checked in.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Board {
    pub sides: [Tactics; 2],
    /// The throw to a base the pitcher was told to make before he pitches.
    pub throw_to: Option<u8>,
    at_bat: (u8, usize, usize),
}

/// One instruction to one side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tactic {
    Pitching(Pitching),
    Batting(Batting),
    Infield(Infield),
    Outfield(Outfield),
    Running(Running),
}

impl Game {
    /// The side of the plate the batter stands on.
    pub fn batter_side(&self) -> Hand {
        let side = self.st.half.batting();
        self.mus[self.mu_ix[side][self.st.next_up[side]]]
            .batter
            .bats
    }

    pub fn tactics(&self, side: usize) -> Tactics {
        self.board.sides[side]
    }

    pub fn order_tactic(&mut self, side: usize, order: Tactic) -> Result<(), &'static str> {
        if self.finished() {
            return Err("The game is over.");
        }
        let at_bat = self.st.half.batting() == side;
        match order {
            Tactic::Batting(_) if !at_bat => return Err("Your club is in the field."),
            Tactic::Pitching(_) | Tactic::Infield(_) | Tactic::Outfield(_) if at_bat => {
                return Err("Your club is at bat.");
            }
            _ => {}
        }
        self.expire_tactics(false);
        let t = &mut self.board.sides[side];
        match order {
            Tactic::Pitching(p) => t.pitching = p,
            Tactic::Batting(b) => t.batting = b,
            Tactic::Infield(i) => t.field.infield = i,
            Tactic::Outfield(o) => t.field.outfield = o,
            Tactic::Running(r) => t.running = r,
        }
        Ok(())
    }

    /// Why the pitcher of `side` cannot throw to `base` before the next pitch, if he cannot.
    pub fn cannot_throw_to(&self, side: usize, base: u8) -> Option<&'static str> {
        let on = |b: u8| (1..=3).contains(&b) && self.st.bases[b as usize - 1].is_some();
        if self.finished() {
            Some("The game is over.")
        } else if self.st.half.batting() == side {
            Some("Your club is at bat.")
        } else if !on(base) {
            Some("No runner is on that base.")
        } else if self.disengagements >= crate::running::FREE_DISENGAGEMENTS {
            Some("Your pitcher has used his two throws. A third one that gets no out is a balk.")
        } else if base == 1 && !self.plan().delivery.hold_first {
            Some("Your first baseman does not hold this runner, so nobody can take the throw.")
        } else {
            None
        }
    }

    /// Have the pitcher throw to `base` before he pitches.
    pub fn order_throw(&mut self, side: usize, base: u8) -> Result<(), &'static str> {
        if let Some(why) = self.cannot_throw_to(side, base) {
            return Err(why);
        }
        self.expire_tactics(false);
        self.board.throw_to = Some(base);
        Ok(())
    }

    /// Forget the instructions whose time is over. `pitched`: a pitch was just thrown.
    pub(crate) fn expire_tactics(&mut self, pitched: bool) {
        let batting = self.st.half.batting();
        let now = (self.st.inning, batting, self.st.next_up[batting]);
        let before = std::mem::replace(&mut self.board.at_bat, now);
        let new_half = (before.0, before.1) != (now.0, now.1);
        for t in &mut self.board.sides {
            if before != now {
                t.pitching = Pitching::Normal;
                t.batting = Batting::Normal;
            }
            if pitched && t.batting == Batting::Take {
                t.batting = Batting::Normal;
            }
            if new_half {
                t.field = FieldCall::default();
            }
        }
        if before != now {
            self.board.throw_to = None;
        }
    }

    pub(crate) fn field_call(&self) -> FieldCall {
        self.board.sides[1 - self.st.half.batting()].field
    }

    /// What both managers want on the next pitch.
    pub(crate) fn pitch_call(&self) -> PitchCall {
        let batting = self.st.half.batting();
        let swing = if self.signs[batting] == crate::orders::StealSign::HitAndRun {
            SwingCall::Always
        } else {
            match self.board.sides[batting].batting {
                Batting::Normal => SwingCall::Free,
                Batting::Take => SwingCall::Never,
                Batting::Patient => SwingCall::Patient,
                Batting::Protect => SwingCall::Protect,
            }
        };
        PitchCall {
            pitching: self.board.sides[1 - batting].pitching,
            swing,
        }
    }
}
