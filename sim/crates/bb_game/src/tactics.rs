//! What a manager tells his players to try (PLAN §10.1; agent-models §7): how to pitch to a
//! batter, when to swing, where the fielders stand, how boldly to run, and a throw to a base.
//!
//! An instruction changes what a player tries to do, never the physics. With none given every
//! player does what he does by himself, so a game without a person's orders does not change.
//! The other club is not told: a batter who is pitched around does not know it.

use crate::game::Game;
use bb_agents::bunt::BuntKind;
use bb_agents::runners_swing::Situation;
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
    /// He bunts to move the runners on.
    Sacrifice,
    /// He bunts to reach first himself.
    BuntForHit,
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
    /// He bunts at a strike.
    Bunt(BuntKind),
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

/// What the battery's and the batter's managers want on one pitch, and the runners and outs.
#[derive(Clone, Copy, Debug, Default)]
pub struct PitchCall {
    pub pitching: Pitching,
    pub swing: SwingCall,
    pub situation: Situation,
}

/// Where the infield stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Infield {
    /// By the batter's side, the runners and the outs, as every club does by itself.
    #[default]
    Auto,
    /// Everyone near the base paths, to throw a runner out at home.
    In,
    /// The first and third basemen only.
    Corners,
    /// The first and third basemen closer still, for a bunt.
    Bunt,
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
    /// The park's height above the sea, ft: outfielders stand deeper where the air is thin
    /// ([`THIN_AIR_BACK_FT`]).
    pub elevation_ft: i16,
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

/// How far from home a drawn-in infielder stands, ft, `(1B, 2B, 3B, SS)`: the mean of those who
/// were in on ground balls with a runner on third in 2023 and 2024 (Savant gives where each
/// responsible fielder started; `analysis/statcast/infield_in.py`; 1,269 men) [S]. Each keeps
/// his usual direction.
const IN_DEPTH_FT: [f64; 4] = [93.0, 109.0, 95.0, 108.0];
/// How far from home the first and third basemen stand when they look for a bunt, ft: the median
/// of those who fielded a bunt in 2025 with runners on first and second and none out (Savant,
/// 5 and 18 men; `analysis/statcast/bunt_fielders.py`) [S].
const BUNT_DEPTH_FT: f64 = 75.0;
/// How far from the foul line a man who guards it stands, m [E].
const GUARD_LINE_M: f64 = 2.0;
/// How much shallower or deeper than usual the outfield stands when told to, ft [E]. Regular
/// outfielders' own average depths differ by about 10 ft either way (Savant 2024).
const OUTFIELD_MOVE_FT: f64 = 20.0;
/// How much deeper the outfield stands for each 1,000 ft of the park's height above
/// [`USUAL_ELEVATION_FT`], ft. Savant 2023-2025, starting spots by plate appearance: at Coors
/// Field (5,190 ft) left, center and right stand 10.0, 10.8 and 7.7 ft (± 1) deeper than the
/// league (docs/calibration/2026-12-26-outfield-depth-by-park.md).
const THIN_AIR_BACK_FT: f64 = 2.0;
/// The mean height of the major league parks, ft (MLB Stats API): the usual spots are for it.
/// Nobody stands shallower in a lower park: that would be 1 ft at most.
const USUAL_ELEVATION_FT: f64 = 500.0;

impl FieldCall {
    /// The spots this call gives in place of the usual `home` (`play::home_positions_for`).
    /// `holds_first`: the first baseman plays by the bag for a runner, and stays there.
    pub(crate) fn place(self, home: &mut [Vec3; 9], bats: Hand, holds_first: bool) {
        let stand_at = |home: &mut [Vec3; 9], i: usize, depth_ft: f64| {
            home[i] *= (depth_ft * 0.3048 / home[i].norm()).min(1.0);
        };
        let come_in = |home: &mut [Vec3; 9], i| stand_at(home, i, IN_DEPTH_FT[i - 2]);
        let by_line = |p: Vec3| {
            let r = p.norm();
            let a = core::f64::consts::FRAC_PI_4 - GUARD_LINE_M / r;
            Vec3::new(r * a.sin() * p.x.signum(), r * a.cos(), 0.0)
        };
        let first = if holds_first { 3 } else { 2 };
        match self.infield {
            Infield::Auto => {}
            Infield::In => (first..6).for_each(|i| come_in(home, i)),
            Infield::Corners => {
                come_in(home, 4);
                if !holds_first {
                    come_in(home, 2);
                }
            }
            Infield::Bunt => {
                stand_at(home, 4, BUNT_DEPTH_FT);
                if !holds_first {
                    stand_at(home, 2, BUNT_DEPTH_FT);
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
        let told = match self.outfield {
            Outfield::Normal => 0.0,
            Outfield::Shallow => -OUTFIELD_MOVE_FT,
            Outfield::Deep => OUTFIELD_MOVE_FT,
        };
        let above_ft = (f64::from(self.elevation_ft) - USUAL_ELEVATION_FT).max(0.0);
        let back_ft = told + THIN_AIR_BACK_FT * above_ft / 1000.0;
        if back_ft != 0.0 {
            for p in &mut home[6..] {
                *p *= 1.0 + back_ft * 0.3048 / p.norm();
            }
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
        more_careful(p, z)
    }
}

/// `p` with `z` more spreads of cushion wanted in every race.
pub(crate) fn more_careful(p: AdvanceParams, z: f64) -> AdvanceParams {
    AdvanceParams {
        caution_z: p.caution_z + z,
        send_two_out_z: p.send_two_out_z + z,
        first_to_third_z: p.first_to_third_z + z,
        ..p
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

    /// The base the pitcher of `side` was told to throw to before he pitches.
    pub fn throw_ordered(&self, side: usize) -> Option<u8> {
        self.board
            .throw_to
            .filter(|_| self.st.half.batting() != side)
    }

    /// Have the pitcher throw to `base` before he pitches, or, with `None`, just pitch.
    pub fn order_throw(&mut self, side: usize, base: Option<u8>) -> Result<(), &'static str> {
        if let Some(why) = base.and_then(|b| self.cannot_throw_to(side, b)) {
            return Err(why);
        }
        self.expire_tactics(false);
        self.board.throw_to = base;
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
        FieldCall {
            elevation_ft: self.res.weather.elevation_ft,
            ..self.board.sides[1 - self.st.half.batting()].field
        }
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
                Batting::Sacrifice => SwingCall::Bunt(BuntKind::Sacrifice),
                Batting::BuntForHit => SwingCall::Bunt(BuntKind::ForHit),
            }
        };
        PitchCall {
            pitching: self.board.sides[1 - batting].pitching,
            swing,
            situation: Situation {
                on: self.st.bases.map(|r| r.is_some()),
                outs: self.st.outs,
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::PitchStep;
    use crate::orders::StealSign;
    use crate::pa::Call;
    use crate::running::Action;

    /// Play whole games, one after the other, and offer `each` every decision point with the
    /// side at bat. It ends when `each` has seen enough.
    fn at_each_pitch(mut each: impl FnMut(&mut Game, usize) -> bool) {
        for seed in 0..60 {
            let mut g = Game::new(seed, false);
            (0..2).for_each(|side| g.person_manages(side));
            while !g.finished() {
                let batting = g.st.half.batting();
                if each(&mut g, batting) {
                    return;
                }
                if g.step_action().is_none() {
                    break;
                }
            }
        }
        panic!("the games never showed enough");
    }

    /// Play on to the next pitch.
    fn pitch(g: &mut Game) -> PitchStep {
        loop {
            match g.step_action().expect("a pitch is to come") {
                Action::Pitch(p) => return p,
                Action::ThrowOver(_) => {}
            }
        }
    }

    #[test]
    fn a_batter_told_to_take_never_swings_and_on_the_hit_and_run_he_always_does() {
        let (mut takes, mut swings, mut free) = (0, 0, [0; 2]);
        at_each_pitch(|g, batting| {
            let mut told = g.clone();
            told.order_tactic(batting, Tactic::Batting(Batting::Take))
                .unwrap();
            assert!(!pitch(&mut told).record.swung);
            takes += 1;
            assert_eq!(told.tactics(batting).batting, Batting::Normal, "one pitch");
            if g.cannot_steal(batting).is_none() {
                let mut told = g.clone();
                told.order_sign(batting, StealSign::HitAndRun).unwrap();
                // Unless a runner is put out by a throw first, a pitch is next.
                if let Some(Action::Pitch(p)) = told.step_action() {
                    assert!(p.record.swung || p.record.call == Call::HitByPitch);
                    assert_eq!(told.steal_sign(batting), StealSign::Free, "one pitch");
                    swings += 1;
                }
            }
            free[usize::from(pitch(&mut g.clone()).record.swung)] += 1;
            takes >= 150 && swings >= 20
        });
        assert!(
            free[0] > 20 && free[1] > 20,
            "by himself he does both: {free:?}"
        );
    }

    #[test]
    fn each_instruction_ends_when_its_time_is_over() {
        let field = FieldCall {
            infield: Infield::In,
            outfield: Outfield::Deep,
            ..Default::default()
        };
        let (mut same, mut next, mut halves) = (0, 0, 0);
        at_each_pitch(|g, batting| {
            let fielding = 1 - batting;
            let mut told = g.clone();
            for order in [
                Tactic::Pitching(Pitching::Around),
                Tactic::Infield(field.infield),
                Tactic::Outfield(field.outfield),
                Tactic::Running(Running::Careful),
            ] {
                told.order_tactic(fielding, order).unwrap();
            }
            told.order_tactic(batting, Tactic::Batting(Batting::Patient))
                .unwrap();
            told.order_tactic(batting, Tactic::Running(Running::Bold))
                .unwrap();
            let up = told.st.next_up[batting];
            if told.step_action().is_none() || told.finished() {
                return false;
            }
            let (us, them) = (told.tactics(fielding), told.tactics(batting));
            let new_half = told.st.half.batting() != batting;
            let new_batter = new_half || told.st.next_up[batting] != up;
            let ends = |ended: bool| {
                if ended {
                    Pitching::Normal
                } else {
                    Pitching::Around
                }
            };
            assert_eq!(us.pitching, ends(new_batter));
            assert_eq!(them.batting == Batting::Patient, !new_batter);
            assert_eq!(
                us.field,
                if new_half {
                    FieldCall::default()
                } else {
                    field
                }
            );
            assert_eq!(
                (us.running, them.running),
                (Running::Careful, Running::Bold)
            );
            same += u32::from(!new_batter);
            next += u32::from(new_batter && !new_half);
            halves += u32::from(new_half);
            same > 20 && next > 20 && halves > 5
        });
    }

    #[test]
    fn the_pitcher_throws_to_the_base_he_was_told_or_the_order_is_refused() {
        let (mut thrown, mut used, mut empty) = ([0; 4], 0, 0);
        at_each_pitch(|g, batting| {
            let fielding = 1 - batting;
            for base in 1..=3 {
                assert!(g.order_throw(batting, Some(base)).is_err(), "at bat");
                let mut told = g.clone();
                match g.cannot_throw_to(fielding, base) {
                    Some(why) => {
                        assert_eq!(told.order_throw(fielding, Some(base)), Err(why));
                        assert_eq!(told.throw_ordered(fielding), None);
                        used += u32::from(why.contains("two throws"));
                        empty += u32::from(why.contains("No runner"));
                    }
                    None => {
                        told.order_throw(fielding, Some(base)).unwrap();
                        assert_eq!(told.throw_ordered(fielding), Some(base));
                        assert_eq!(told.throw_ordered(batting), None);
                        let Some(Action::ThrowOver(p)) = told.step_action() else {
                            panic!("he pitched");
                        };
                        assert_eq!(p.contest.base, base);
                        assert_eq!(told.throw_ordered(fielding), None, "one throw");
                        thrown[base as usize] += 1;
                        // The manager may think again.
                        let mut calm = g.clone();
                        calm.order_throw(fielding, Some(base)).unwrap();
                        calm.order_throw(fielding, None).unwrap();
                        assert_eq!(calm.throw_ordered(fielding), None);
                    }
                }
            }
            // Use both throws up at times, so that a third is refused.
            if g.cannot_throw_to(fielding, 1).is_none() {
                g.order_throw(fielding, Some(1)).unwrap();
            }
            thrown[1..].iter().all(|&n| n > 3) && used > 3 && empty > 3
        });
    }

    #[test]
    fn only_the_side_it_is_for_can_give_an_instruction() {
        let mut g = Game::new(2, false);
        let batting = g.st.half.batting();
        let fielding = 1 - batting;
        assert!(
            g.order_tactic(fielding, Tactic::Batting(Batting::Take))
                .is_err()
        );
        for order in [
            Tactic::Pitching(Pitching::Attack),
            Tactic::Infield(Infield::In),
            Tactic::Outfield(Outfield::Deep),
        ] {
            assert!(g.order_tactic(batting, order).is_err());
            g.order_tactic(fielding, order).unwrap();
        }
        // The computer starts with nothing left over from the person.
        g.computer_manages(fielding);
        assert_eq!(g.tactics(fielding), Tactics::default());
        while g.step_action().is_some() {}
        assert!(g.order_tactic(0, Tactic::Running(Running::Bold)).is_err());
    }

    #[test]
    fn the_same_instructions_give_the_same_game_and_none_change_nothing() {
        let play = |orders: &[Tactic]| {
            let mut g = Game::new(4, false);
            while !g.finished() {
                let batting = g.st.half.batting();
                for &order in orders {
                    let side = match order {
                        Tactic::Batting(_) | Tactic::Running(_) => batting,
                        _ => 1 - batting,
                    };
                    g.order_tactic(side, order).unwrap();
                }
                g.step_action();
            }
            g.finish().digest
        };
        let none = [
            Tactic::Pitching(Pitching::Normal),
            Tactic::Batting(Batting::Normal),
            Tactic::Infield(Infield::Auto),
            Tactic::Outfield(Outfield::Normal),
            Tactic::Running(Running::Normal),
        ];
        assert_eq!(play(&none), play(&[]));
        let some = [
            Tactic::Pitching(Pitching::Attack),
            Tactic::Batting(Batting::Protect),
            Tactic::Outfield(Outfield::Shallow),
        ];
        assert_eq!(play(&some), play(&some));
        assert_ne!(play(&some), play(&[]));
    }

    #[test]
    fn outfielders_stand_deeper_in_thin_air() {
        for bats in [Hand::Left, Hand::Right] {
            let usual = crate::play::home_positions_for(bats, false, false, 0);
            let at = |elevation_ft| {
                let mut home = usual;
                FieldCall {
                    elevation_ft,
                    ..Default::default()
                }
                .place(&mut home, bats, false);
                home
            };
            assert_eq!(at(0), usual);
            assert_eq!(at(500), usual);
            let high = at(5190);
            assert_eq!(high[..6], usual[..6], "infielders stay");
            for i in 6..9 {
                let back_ft = (high[i].norm() - usual[i].norm()) / 0.3048;
                assert!((back_ft - 9.38).abs() < 1e-9, "{i}: {back_ft}");
                assert!(high[i].cross(usual[i]).norm() < 1e-9, "straight back");
            }
        }
    }

    #[test]
    fn the_fielders_stand_where_they_are_told() {
        let spots = |bats, holds, infield, outfield| {
            let mut home = crate::play::home_positions_for(bats, holds, false, 0);
            FieldCall {
                infield,
                outfield,
                elevation_ft: 0,
            }
            .place(&mut home, bats, holds);
            home
        };
        // How far a spot is past the line from first or third to second, m.
        let past_path = |p: Vec3| {
            (p.x.abs() + p.y) / core::f64::consts::SQRT_2 - crate::play::base_pos(1).norm()
        };
        for bats in [Hand::Left, Hand::Right] {
            for holds in [false, true] {
                let told = |infield, outfield| spots(bats, holds, infield, outfield);
                let usual = told(Infield::Auto, Outfield::Normal);
                assert_eq!(
                    usual,
                    crate::play::home_positions_for(bats, holds, false, 0)
                );
                let drawn = told(Infield::In, Outfield::Normal);
                let shift = told(Infield::Shift, Outfield::Normal);
                let lines = told(Infield::Lines, Outfield::Normal);
                for i in 2..6 {
                    if holds && i == 2 {
                        for home in [drawn, shift, lines] {
                            assert_eq!(home[2], usual[2], "he holds the runner");
                        }
                        continue;
                    }
                    // The men at the corners are at the edge of the grass, those in the middle on
                    // the dirt near the base path.
                    let limit = if i == 2 || i == 4 { 1.5 } else { 3.0 };
                    assert!(past_path(drawn[i]) < limit, "{i} is in");
                    assert!(drawn[i].y > 0.0 && drawn[i].norm() <= usual[i].norm());
                }
                for home in [lines, drawn] {
                    for p in home {
                        assert!(p.x.abs() <= p.y + 1e-9 || p.y <= 0.0, "in fair ground");
                    }
                }
                assert!(lines[4].x.abs() / lines[4].y > usual[4].x.abs() / usual[4].y);
                // Three men on the side he pulls to: right field for a left-handed batter.
                let pull = if bats == Hand::Left { 1.0 } else { -1.0 };
                let men = shift[2..6].iter().filter(|p| p.x * pull > 0.0).count();
                assert_eq!(men, 3, "{bats:?} {holds}");
                let depth = |home: [Vec3; 9]| home[6..].iter().map(|p| p.norm()).sum::<f64>();
                assert!(depth(told(Infield::Auto, Outfield::Shallow)) < depth(usual));
                assert!(depth(told(Infield::Auto, Outfield::Deep)) > depth(usual));
            }
        }
    }
}
