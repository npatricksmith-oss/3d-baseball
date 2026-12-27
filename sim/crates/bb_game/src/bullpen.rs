//! Warm-ups in the bullpen and mound visits, for a side that a person manages (PLAN §10.1;
//! agent-models §2.5, §7).
//!
//! A reliever gets ready by throwing, and that takes game time. One who comes in before he is
//! ready throws like a worn-out pitcher until he has thrown enough. The clock here counts
//! pitches and breaks, never how fast the person watches. The computer's relievers come in ready
//! (`crate::manager`): it is taken to have warmed them up in time.

use crate::game::Game;
use bb_rules::Half;
use bb_rules::subs::PlayerId;

/// Pitches in the bullpen until he is ready [E] (agent-models §2.5).
pub const READY_PITCHES: u32 = 20;
/// The time that takes, s.
const READY_S: u32 = READY_PITCHES * PEN_PITCH_S;
/// Time for one of them, s: ready takes six minutes [E] (agent-models §2.5).
pub const PEN_PITCH_S: u32 = 18;
/// A ready pitcher who sits this long is cold again, s [E] (agent-models §2.5).
pub const COLD_AFTER_S: u32 = 900;
/// Effort of one bullpen pitch past the first [`READY_PITCHES`] of the game [E] (agent-models
/// §2.5). A usual warm-up is already part of a reliever's stamina.
pub const EXTRA_EFFORT: f64 = 0.4;
/// Pitchers who can throw in the bullpen at the same time [C].
pub const PEN_MOUNDS: usize = 2;
/// Pitches on the mound for a new pitcher before the first batter [C] (the usual number: OBR
/// 5.07(b) leaves it to the league).
pub const MOUND_PITCHES: u32 = 8;

/// Game time from one pitch or throw to the next, between half-innings, and for a mound visit,
/// s [E] (data-formats §2.2).
const PITCH_GAP_S: u32 = 20;
const HALF_GAP_S: u32 = 120;
const VISIT_S: u32 = 30;
/// Mound visits in nine innings [S: MLB glossary, "Mound Visit"].
const VISITS: u8 = 4;
/// A usual inning of a pitcher [C]: about 4.3 batters and 16 pitches in MLB.
const INNING_PITCHES: f64 = 16.0;
const INNING_BATTERS: u32 = 4;

/// One reliever who has thrown in the bullpen.
#[derive(Clone, Copy, Debug, PartialEq)]
struct WarmArm {
    player: PlayerId,
    throwing: bool,
    /// Time spent on this warm-up, up to [`READY_S`], and on all of them in the game, s.
    warm_s: u32,
    total_s: u32,
    /// Time since he stopped, s.
    idle_s: u32,
}

/// One side's bullpen and mound visits.
#[derive(Clone, Debug)]
pub(crate) struct Bullpen {
    arms: Vec<WarmArm>,
    visits_left: u8,
    /// The pitcher visited last, and the inning.
    visited: Option<(PlayerId, u8)>,
    /// Time since the computer took over, s.
    away_s: u32,
}

impl Default for Bullpen {
    fn default() -> Self {
        Bullpen {
            arms: Vec::new(),
            visits_left: VISITS,
            visited: None,
            away_s: 0,
        }
    }
}

impl WarmArm {
    fn pass(&mut self, mut seconds: u32) {
        if self.throwing {
            let used = seconds.min(READY_S - self.warm_s);
            self.warm_s += used;
            self.total_s += used;
            if self.warm_s < READY_S {
                return;
            }
            // Ready: he sits down by himself.
            self.throwing = false;
            self.idle_s = 0;
            seconds -= used;
        }
        self.idle_s += seconds;
        if self.idle_s >= COLD_AFTER_S {
            self.warm_s = 0;
        }
    }
}

/// How a reliever's warm-up stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Warmth {
    pub throwing: bool,
    /// Pitches of the game until he is ready if he throws from now on, 0 when he is.
    pub wait: u32,
}

impl Bullpen {
    /// The computer takes over: it has its relievers ready in its own way.
    pub(crate) fn empty(&mut self) {
        self.arms.clear();
        self.away_s = 0;
    }

    fn arm(&self, player: PlayerId) -> Option<&WarmArm> {
        self.arms.iter().find(|a| a.player == player)
    }

    fn pass(&mut self, seconds: u32) {
        self.away_s += seconds;
        self.arms.iter_mut().for_each(|a| a.pass(seconds));
    }

    /// How many pitches he still lacks when he faces his first batter, and the effort he has
    /// spent on more than one warm-up.
    fn at_entry(&self, player: PlayerId) -> (f64, f64) {
        let pitches = |s: u32| f64::from(s) / f64::from(PEN_PITCH_S);
        let (warm, total) = self.arm(player).map_or((0, 0), |a| (a.warm_s, a.total_s));
        (
            (f64::from(READY_PITCHES - MOUND_PITCHES) - pitches(warm)).max(0.0),
            EXTRA_EFFORT * pitches(total.saturating_sub(READY_S)),
        )
    }
}

impl Game {
    /// Time goes by for one pitch or throw to a base, made in inning and half `before`.
    pub(crate) fn pass_time(&mut self, before: (u8, Half)) {
        let half = before != (self.st.inning, self.st.half);
        let seconds = PITCH_GAP_S + if half { HALF_GAP_S } else { 0 };
        let new_inning = before.0 != self.st.inning;
        for pen in &mut self.pens {
            pen.pass(seconds);
            // One more in the ninth for a side with none left, and one for each extra inning.
            if new_inning && (self.st.inning > 9 || (self.st.inning == 9 && pen.visits_left == 0)) {
                pen.visits_left += 1;
            }
        }
    }

    pub fn warmth(&self, side: usize, player: PlayerId) -> Warmth {
        let arm = self.pens[side].arm(player);
        Warmth {
            throwing: arm.is_some_and(|a| a.throwing),
            wait: (READY_S - arm.map_or(0, |a| a.warm_s)).div_ceil(PITCH_GAP_S),
        }
    }

    /// Someone in the bullpen is ready, or getting ready.
    pub(crate) fn pen_busy(&self, side: usize) -> bool {
        let pen = self.pen_view(side);
        pen.iter().any(|p| p.warmth.throwing || p.warmth.wait == 0)
    }

    /// The reliever who should start to warm up now, because the pitcher of `side` will not go
    /// much longer: a starter who would come out after one more inning like his others, or any
    /// reliever, who rarely pitches a second one. Nobody while the bullpen is at work.
    pub fn time_to_warm_up(&self, side: usize) -> Option<PlayerId> {
        let work = self.staffs[side].on_mound();
        let last = self.st.inning >= 9 && crate::manager::lead(self, side) > 0;
        if self.finished() || last || self.pen_busy(side) {
            return None;
        }
        let mut later = self.clone();
        later.st.inning += 1;
        if work.starter {
            let staff = &mut later.staffs[side];
            staff.arm.effort += INNING_PITCHES;
            let work = staff.work.last_mut().expect("a pitcher");
            work.pitches += INNING_PITCHES as u32;
            work.batters += INNING_BATTERS;
            if !crate::manager::should_pull(&later, side) {
                return None;
            }
        }
        crate::manager::choose_reliever(&later, side)
    }

    /// The computer gives `side` back to the person. If a reliever will be needed soon, the
    /// computer has had him throw while it managed.
    pub(crate) fn take_over_pen(&mut self, side: usize) {
        let Some(player) = self.time_to_warm_up(side) else {
            return;
        };
        let warm_s = self.pens[side].away_s.min(READY_S);
        self.pens[side].arms.push(WarmArm {
            player,
            throwing: warm_s < READY_S,
            warm_s,
            total_s: warm_s,
            idle_s: 0,
        });
    }

    /// Have a reliever start to throw in the bullpen, or, with `false`, stop.
    pub fn order_warm_up(
        &mut self,
        side: usize,
        player: PlayerId,
        start: bool,
    ) -> Result<(), &'static str> {
        if self.finished() {
            return Err("The game is over.");
        }
        let view = self.pen_view(side);
        let Some(now) = view.iter().find(|p| p.id == player).map(|p| p.warmth) else {
            return Err("That pitcher is not available.");
        };
        if now.throwing == start || (start && now.wait == 0) {
            return Ok(()); // He is at it, or he is ready.
        }
        if start && view.iter().filter(|p| p.warmth.throwing).count() >= PEN_MOUNDS {
            return Err("Two pitchers are already throwing. Stop one of them first.");
        }
        let arms = &mut self.pens[side].arms;
        match arms.iter_mut().find(|a| a.player == player) {
            Some(arm) => (arm.throwing, arm.idle_s) = (start, 0),
            None => arms.push(WarmArm {
                player,
                throwing: true,
                warm_s: 0,
                total_s: 0,
                idle_s: 0,
            }),
        }
        Ok(())
    }

    /// The new pitcher of `side`, whom a person brought in, starts as warm as he is.
    pub(crate) fn enter_from_pen(&mut self, side: usize, player: PlayerId) {
        let (cold, effort) = self.pens[side].at_entry(player);
        let arm = &mut self.staffs[side].arm;
        arm.cold = cold;
        arm.effort += effort;
    }

    pub fn visits_left(&self, side: usize) -> u8 {
        self.pens[side].visits_left
    }

    /// Why a coach of `side` cannot visit his pitcher now, if he cannot.
    pub fn cannot_visit(&self, side: usize) -> Option<&'static str> {
        let pen = &self.pens[side];
        if self.finished() {
            Some("The game is over.")
        } else if self.st.half.batting() == side {
            Some("Your club is at bat.")
        } else if pen.visits_left == 0 {
            Some("Your club has no mound visits left.")
        } else if pen.visited == Some((self.staffs[side].on_mound().player_id, self.st.inning)) {
            // OBR 5.10(l): the second trip to a pitcher in an inning takes him out.
            Some("After a second visit in the same inning your pitcher must leave.")
        } else {
            None
        }
    }

    /// Visit the mound. It gives the bullpen time, and does nothing for the pitcher himself.
    pub fn order_visit(&mut self, side: usize) -> Result<(), &'static str> {
        if let Some(why) = self.cannot_visit(side) {
            return Err(why);
        }
        let pitcher = self.staffs[side].on_mound().player_id;
        self.pens[side].visits_left -= 1;
        self.pens[side].visited = Some((pitcher, self.st.inning));
        self.pens.iter_mut().for_each(|pen| pen.pass(VISIT_S));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::running::Action;

    fn my_game(seed: u64) -> Game {
        let mut g = Game::new(seed, false);
        g.person_manages(1);
        g
    }

    /// Play one pitch or throw. Returns whether a new half-inning began.
    fn step(g: &mut Game) -> bool {
        let before = (g.st.inning, g.st.half);
        g.step_action().expect("the game goes on");
        before != (g.st.inning, g.st.half)
    }

    #[test]
    fn a_reliever_gets_ready_in_time_and_goes_cold_again() {
        let mut g = my_game(3);
        let id = g.pen_view(1)[0].id;
        let cold = g.warmth(1, id);
        assert_eq!((cold.throwing, cold.wait), (false, 18));
        g.order_warm_up(1, id, true).unwrap();
        let (mut last, mut ready_at, mut time) = (cold.wait, None, 0);
        for _ in 0..200 {
            time += if step(&mut g) {
                PITCH_GAP_S + HALF_GAP_S
            } else {
                PITCH_GAP_S
            };
            let now = g.warmth(1, id);
            match ready_at {
                None if now.wait == 0 => {
                    assert!(!now.throwing, "he sits down when he is ready");
                    // Six minutes, to the next pitch or break.
                    assert!(
                        (READY_S..READY_S + PITCH_GAP_S + HALF_GAP_S).contains(&time),
                        "{time}"
                    );
                    ready_at = Some(time);
                }
                None => {
                    assert!(now.throwing && now.wait < last);
                    last = now.wait;
                }
                Some(_) if now.wait > 0 => {
                    assert_eq!(now, cold);
                    assert!(
                        (READY_S + COLD_AFTER_S..READY_S + COLD_AFTER_S + PITCH_GAP_S + HALF_GAP_S)
                            .contains(&time),
                        "{time}"
                    );
                    return;
                }
                Some(_) => {}
            }
        }
        panic!("he never went cold");
    }

    #[test]
    fn a_cold_reliever_is_wild_until_he_has_thrown_enough() {
        let mut g = my_game(3);
        let pen: Vec<_> = g.pen_view(1).iter().map(|p| p.id).collect();
        g.order_warm_up(1, pen[1], true).unwrap();
        while g.warmth(1, pen[1]).wait > 0
            || g.st.half.batting() == 1
            || g.pitcher_must_stay(1).is_some()
        {
            step(&mut g);
            // His own side can bat so long that he goes cold again.
            let now = g.warmth(1, pen[1]);
            if now.wait > 0 && !now.throwing {
                g.order_warm_up(1, pen[1], true).unwrap();
            }
        }
        let mut ready = g.clone();
        ready.order_pitcher(1, pen[1]).unwrap();
        assert!(ready.staffs[1].arm.tired().is_fresh());
        assert_eq!(ready.mound_view(1).condition, "Fresh");
        g.order_pitcher(1, pen[0]).unwrap();
        assert_eq!(g.mound_view(1).condition, "Not loose yet");
        let mut before = g.staffs[1].arm.tired();
        assert!(before.command > 1.5 && before.speed < 1.0);
        let mut pitches = 0;
        while !before.is_fresh() {
            if let Some(Action::Pitch(_)) = g.step_action() {
                pitches += u32::from(g.staffs[1].on_mound().pitches > pitches);
            }
            let now = g.staffs[1].arm.tired();
            assert!(now.command <= before.command);
            before = now;
        }
        assert_eq!(pitches, 12, "eight on the mound and twelve to batters");
    }

    #[test]
    fn two_can_throw_and_a_second_warm_up_costs_strength() {
        let mut g = my_game(4);
        let pen: Vec<_> = g.pen_view(1).iter().map(|p| p.id).collect();
        g.order_warm_up(1, pen[0], true).unwrap();
        g.order_warm_up(1, pen[1], true).unwrap();
        assert!(g.order_warm_up(1, pen[2], true).is_err());
        g.order_warm_up(1, pen[0], false).unwrap();
        g.order_warm_up(1, pen[2], true).unwrap();
        let other = g.pen_view(0)[0].id;
        assert!(g.order_warm_up(1, other, true).is_err(), "not our player");
        g.pens[1].pass(READY_S);
        assert_eq!(g.pens[1].at_entry(pen[1]), (0.0, 0.0));
        g.pens[1].pass(COLD_AFTER_S);
        g.order_warm_up(1, pen[1], true).unwrap();
        g.pens[1].pass(READY_S);
        let (cold, effort) = g.pens[1].at_entry(pen[1]);
        assert_eq!(cold, 0.0);
        assert!((effort - f64::from(READY_PITCHES) * EXTRA_EFFORT).abs() < 1e-9);
    }

    #[test]
    fn a_visit_gives_the_bullpen_time_and_there_are_only_a_few() {
        let mut g = my_game(5);
        let id = g.pen_view(1)[0].id;
        g.order_warm_up(1, id, true).unwrap();
        while g.st.half.batting() == 1 {
            step(&mut g);
        }
        let before = g.warmth(1, id).wait;
        assert_eq!(g.visits_left(1), VISITS);
        g.order_visit(1).unwrap();
        assert!(g.warmth(1, id).wait < before);
        assert!(g.order_visit(1).is_err(), "twice in an inning");
        let (mut at_bat, mut none_left) = (false, false);
        loop {
            step(&mut g);
            let why = g.cannot_visit(1);
            if g.st.inning == 9 {
                break;
            }
            if g.st.half.batting() == 1 {
                assert!(why.is_some());
                at_bat = true;
            } else if g.visits_left(1) == 0 {
                assert!(why.is_some());
                none_left = true;
            } else if why.is_none() {
                g.order_visit(1).unwrap();
            }
        }
        assert!(at_bat && none_left);
        assert_eq!(g.visits_left(1), 1, "one more in the ninth");
    }

    #[test]
    fn the_computers_relievers_come_in_ready() {
        let mut changes = 0;
        for seed in 0..4 {
            let mut g = Game::new(seed, false);
            while g.step_action().is_some() {
                assert!((0..2).all(|side| g.staffs[side].arm.cold == 0.0));
            }
            changes += g.staff(0).work.len() + g.staff(1).work.len() - 2;
        }
        assert!(changes > 0);
    }

    #[test]
    fn the_computer_gives_the_club_back_with_a_man_ready_when_he_is_needed() {
        let (mut ready, mut calm) = (0, 0);
        for seed in 0..4 {
            let mut g = Game::new(seed, false);
            let mut steps = 0;
            while g.step_action().is_some() && !g.finished() {
                steps += 1;
                let mut mine = g.clone();
                mine.computer_manages(1);
                mine.person_manages(1);
                assert!(
                    mine.pen_view(1).iter().all(|p| p.warmth.wait > 0),
                    "no time went by"
                );
                let wanted = g.time_to_warm_up(1);
                g.person_manages(1);
                let warm = g
                    .pen_view(1)
                    .iter()
                    .find(|p| p.warmth.wait == 0)
                    .map(|p| p.id);
                if steps > 30 {
                    assert_eq!(warm, wanted);
                    ready += u32::from(warm.is_some());
                    calm += u32::from(warm.is_none());
                }
                // Back to the computer, as if nothing had been asked.
                g.person[1] = false;
                g.pens[1].arms.clear();
            }
        }
        assert!(ready > 0 && calm > 0);
    }

    #[test]
    fn the_coach_calls_for_a_warm_up_before_the_change() {
        let (mut called, mut changed) = (0, 0);
        for seed in 0..6 {
            let mut g = my_game(seed);
            let mut asked = false;
            while !g.finished() {
                let starter = g.staff(1).on_mound().starter;
                let advice = g.advice(1).unwrap_or_default();
                if let Some(id) = g.time_to_warm_up(1) {
                    assert!(advice.contains("warm up") || !advice.starts_with("Bring in"));
                    g.order_warm_up(1, id, true).unwrap();
                    assert_eq!(g.time_to_warm_up(1), None, "one is enough");
                    called += u32::from(starter);
                    asked |= starter;
                } else if starter && asked && g.pitcher_must_stay(1).is_none() {
                    // He follows the coach: the reliever is ready in time.
                    let ready = g
                        .pen_view(1)
                        .iter()
                        .find(|p| p.warmth.wait == 0)
                        .map(|p| p.id);
                    if let Some(id) = ready
                        && crate::manager::should_pull(&g, 1)
                    {
                        g.order_pitcher(1, id).unwrap();
                        assert_eq!(g.staffs[1].arm.cold, 0.0);
                        changed += 1;
                    }
                }
                g.step_action();
            }
        }
        assert!(
            called > 2 && changed > 2,
            "{called} calls, {changed} changes"
        );
    }
}
