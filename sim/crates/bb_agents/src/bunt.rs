//! The bunt (agent-models §3.9): he turns to the pitcher, holds the bat nearly still across the
//! plate in front of him with the barrel above his hands, and lets the pitch come to it.
//!
//! There is no swing to time. He watches the pitch, pulls the bat back from a ball, and moves
//! the barrel to the height of a strike. The world resolves the contact as for any swing
//! (physics-spec §8.4). The numbers are in docs/calibration/2026-12-27-bunts.md.

use crate::swing::{
    BatterAttrs, SwingTemplate, default_launch_target, load_bat_state, spherical_axis_omega,
};
use bb_math::units::DEG;
use bb_math::{Vec3, m};
use bb_observe::Hand;
use bb_physics::contact::{BatKinematics, BatPose};

/// Why he bunts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuntKind {
    /// He gives himself up to move a runner on, or to bring one home from third (a safety
    /// squeeze).
    Sacrifice,
    /// He bunts to reach first himself, and shows it late.
    ForHit,
}

/// Where the bat meets the ball, m toward the pitcher from the back point of the plate: just in
/// front of the plate, so that the ball comes down in fair ground [S: Little League University,
/// "Bunting 101"; the distance E].
pub const CONTACT_Y_M: f64 = 0.65;
/// The barrel above the hands, as he waits and as the ball comes: he takes it nearly level to
/// the ball [S: the same; the angles E, from ten big leaguers' bunts on video, 2026].
const BARREL_UP_RAD: [f64; 2] = [22.0 * DEG, 8.0 * DEG];
/// How far above the top of the zone the barrel waits, m [E: the same].
const WAITS_ABOVE_M: f64 = 0.08;
/// How fast the barrel goes toward the ball at contact, m/s [D: fitted to the exit speed of 291
/// fair bunts, Statcast 2025, median 34 mph]. A bat held still would send a ball met squarely
/// off at about 20 mph.
pub const PUSH_MPS: f64 = 3.6;
/// How long before the contact he begins to push, s. Until then he holds the bat still, or takes
/// it to the ball's height [E: eleven big leaguers' bunts on video, 2026].
const PUSH_S: f64 = 0.12;
/// How far above the middle of the ball he holds the middle of the bat, m, so that the ball goes
/// down [D: fitted to the same bunts' launch angles].
pub const ON_TOP_M: f64 = 0.012;
/// SD of the height at which he really holds the bat, for an average hitter, m [D: fitted to the
/// 8% of the bunts tried that missed the ball].
pub const HOLD_SIGMA_M: f64 = 0.014;
/// SD of the direction in which he really turns the bat, rad [D: fitted to the same bunts].
pub const TURN_SIGMA_RAD: f64 = 9.0 * DEG;
/// The bat's turn for each unit of the direction he wants. The ball keeps part of its speed
/// along the bat, so it leaves farther to the side than the bat faces [D: from the collision].
pub const TURN_SHARE: f64 = 0.40;
/// He offers at a pitch when he gives it at least this chance to be a strike [D: 30% of the
/// pitches that big leaguers bunted at were outside the zone].
pub const OFFERS_AT: f64 = 0.20;

/// He follows the ball with the barrel until this long before it arrives, s: the time a hand
/// needs to answer a target that moves [S: Brenner & Smeets 1997, about 110 ms]. A swinging bat
/// is heavier to turn (`SwingTemplate::adj_cutoff_s`).
pub const FOLLOWS_UNTIL_S: f64 = 0.110;

/// How long before the pitch arrives he begins to turn, s after the release: on a sacrifice he
/// is ready before the ball leaves the hand, and for a hit he waits until the pitcher's arm
/// comes [E: about half a second before the contact in five bunts for a hit on video, 2026].
const TURNS_AT_S: [f64; 2] = [-0.60, -0.10];
/// How long the turn takes, s [E].
const TURN_S: f64 = 0.24;
/// After the contact the bat comes to rest in this time, s [E].
const REST_S: f64 = 0.10;
/// Then he brings it back in front of his chest, this much higher than it waited for the pitch,
/// m, in this time, s [E: twelve bunts on video, 2026].
const TO_CHEST_M: f64 = 0.04;
const TO_CHEST_S: f64 = 0.28;
/// How long he takes to pull the bat back, s, and how much of the way to his stance it goes [E].
pub const PULL_BACK_S: f64 = 0.15;
const PULL_BACK_SHARE: f64 = 0.55;
/// A hitter who stays in the box holds the bat there for a moment, s, and then takes this long
/// to bring it back to his stance [E].
const LOOKS_S: f64 = 0.25;
const HOME_S: f64 = 0.60;

/// Where his eyes are when he bunts: he faces the pitcher and bends his knees, so that he looks
/// just over the bat (agent-models §3.9) [S: coaching; the distances E].
pub fn eye_point(bats: Hand, height: f64) -> Vec3 {
    let side = SwingTemplate::side(bats);
    Vec3::new(-0.45 * side, 0.30, 0.62 * height)
}

impl BuntKind {
    /// When he starts to turn to the pitcher, s after the release.
    pub fn turns_at(self) -> f64 {
        TURNS_AT_S[usize::from(self == BuntKind::ForHit)]
    }
}

/// One bunt: where the bat is at every moment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bunt {
    pub kind: BuntKind,
    /// The barrel's meeting point at the contact.
    pub barrel: Vec3,
    /// The horizontal direction the bat faces, rad (positive toward first base).
    pub faces: f64,
    /// When he expects the ball there, s after the release.
    pub t_c: f64,
    /// When he pulls the bat back from a ball.
    pub t_back: Option<f64>,
    /// Knob, direction and height angle before he turns.
    stance: (Vec3, f64, f64),
    /// Where the barrel waits: the top of the zone, over the middle of the plate.
    ready: Vec3,
    side: f64,
    u_barrel: f64,
    u_cm: f64,
}

/// How far off he holds the bat: the height of the barrel, m, and the way it faces, rad.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hold {
    pub height: f64,
    pub turn: f64,
}

/// The bat a bunt needs to know: from the knob to the barrel's meeting point and to its center
/// of mass, m.
#[derive(Clone, Copy, Debug)]
pub struct Reach {
    pub barrel: f64,
    pub cm: f64,
}

/// `s` and `ds/du` of a smooth step.
fn step(u: f64) -> (f64, f64) {
    let u = u.clamp(0.0, 1.0);
    (u * u * (3.0 - 2.0 * u), 6.0 * u * (1.0 - u))
}

impl Bunt {
    /// `ball`: where he expects the ball at [`CONTACT_Y_M`]; `spray`: where he wants it to go,
    /// rad from straight ahead, positive toward first base.
    pub fn plan(
        batter: &BatterAttrs,
        template: &SwingTemplate,
        kind: BuntKind,
        reach: Reach,
        ball: Vec3,
        t_c: f64,
        spray: f64,
    ) -> Self {
        let pivot = template.pivot(batter);
        let spot = Vec3::new(pivot.x, pivot.y, 0.0);
        let launch = default_launch_target(batter, spot);
        let ready = Vec3::new(
            0.0,
            CONTACT_Y_M - 0.5 * PUSH_MPS * PUSH_S,
            template.zone_top_frac * batter.height + WAITS_ABOVE_M,
        );
        Self {
            kind,
            barrel: ball + Vec3::new(0.0, 0.0, ON_TOP_M),
            faces: spray * TURN_SHARE,
            t_c,
            t_back: None,
            stance: load_bat_state(batter, spot, launch, 0.0, 1.0, None),
            ready,
            side: SwingTemplate::side(batter.bats),
            u_barrel: reach.barrel,
            u_cm: reach.cm,
        }
    }

    /// The same bunt with the bat held a little off.
    pub fn held(mut self, off: Hold) -> Self {
        self.barrel.z += off.height;
        self.faces += off.turn;
        self
    }

    /// Where the bat points across the plate, from the knob to the barrel, and how it turns.
    fn across(&self, t: f64) -> (Vec3, Vec3) {
        let t0 = self.kind.turns_at() + TURN_S;
        let span = self.t_c - t0;
        let (s, ds) = step((t - t0) / span);
        let [waits, meets] = BARREL_UP_RAD;
        let up = waits + (meets - waits) * s;
        spherical_axis_omega(
            -self.side * self.faces,
            up,
            0.0,
            (meets - waits) * ds / span,
            self.side,
        )
    }

    /// Barrel point and its velocity, once the bat is across the plate.
    fn barrel_at(&self, t: f64) -> (Vec3, Vec3) {
        let push = Vec3::new(m::sin(self.faces), m::cos(self.faces), 0.0) * PUSH_MPS;
        let t0 = self.kind.turns_at() + TURN_S;
        if t >= self.t_c {
            let u = ((t - self.t_c) / REST_S).min(1.0);
            let stops = self.barrel + push * (0.5 * REST_S);
            let chest = self.ready + Vec3::new(0.0, 0.0, TO_CHEST_M);
            let (w, dw) = step((t - self.t_c - 0.5 * REST_S) / TO_CHEST_S);
            return (
                self.barrel + push * (REST_S * (u - 0.5 * u * u)) + (chest - stops) * w,
                push * (1.0 - u) + (chest - stops) * (dw / TO_CHEST_S),
            );
        }
        // He takes it to the ball's height, and pushes only at the end.
        let span = self.t_c - t0;
        let (w, dw) = step((t - t0) / span);
        let way = self.barrel - push * (0.5 * PUSH_S) - self.ready;
        let u = ((t - self.t_c) / PUSH_S + 1.0).max(0.0);
        (
            self.ready + way * w + push * (0.5 * PUSH_S * u * u),
            way * (dw / span) + push * u,
        )
    }

    /// Whether the bat was still across the plate when the ball came.
    pub fn offered(&self) -> bool {
        self.t_back.is_none()
    }

    /// The last moment at which the bat still moves.
    pub fn t_end(&self) -> f64 {
        self.t_back
            .map_or(self.t_c + 0.5 * REST_S + TO_CHEST_S, |t| t + PULL_BACK_S)
    }

    /// When he begins to take the bat back to his stance if he stays in the box, and when it is
    /// there.
    pub fn goes_home(&self) -> [f64; 2] {
        let from = self.t_end() + LOOKS_S;
        [from, from + HOME_S]
    }

    /// The bat of a hitter who stays in the box: the same bunt, and then back to his stance.
    pub fn at_and_home(&self, t: f64) -> BatKinematics {
        self.posed(t, step((t - self.goes_home()[0]) / HOME_S))
    }

    /// The bunt at `t`, with the bat this share of the way home (and the share's own rate).
    fn posed(&self, t: f64, (home, dhome): (f64, f64)) -> BatKinematics {
        let knob0 = self.stance.0;
        // The pulled-back bat goes back the way it came.
        let (seen, left, dleft) = match self.t_back {
            Some(t_back) if t > t_back => {
                let (s, ds) = step((t - t_back) / PULL_BACK_S);
                (
                    t_back,
                    1.0 - PULL_BACK_SHARE * s,
                    -PULL_BACK_SHARE * ds / PULL_BACK_S,
                )
            }
            _ => (t, 1.0, 0.0),
        };
        let (left, dleft) = (
            left * (1.0 - home),
            dleft * (1.0 - home) - left * dhome / HOME_S,
        );
        let (turned, dturned) = step((seen - self.kind.turns_at()) / TURN_S);
        let dturned = if seen < t { 0.0 } else { dturned / TURN_S };
        let (w, dw) = (turned * left, turned * dleft + dturned * left);
        // The barrel takes the shortest way: up over his hands and down to the plate.
        let (_, az, el) = self.stance;
        let (from, _) = spherical_axis_omega(az, el, 0.0, 0.0, self.side);
        let (across, tips) = self.across(seen);
        let turn = from.cross(across);
        let angle = m::atan2(turn.norm(), from.dot(across));
        let turn = turn * (1.0 / turn.norm());
        let axis = from * m::cos(angle * w) + turn.cross(from) * m::sin(angle * w);
        let tips = if seen < t { Vec3::ZERO } else { tips };
        let omega = turn * (angle * dw) + tips;
        let (barrel, v) = self.barrel_at(seen);
        let v = if seen < t { Vec3::ZERO } else { v };
        let knob1 = barrel - across * self.u_barrel;
        let knob = knob0 + (knob1 - knob0) * w;
        let v = v - tips.cross(across * self.u_barrel);
        let v_knob = v * w + (knob1 - knob0) * dw;
        BatKinematics {
            knob,
            axis,
            v_cm: v_knob + omega.cross(axis * self.u_cm),
            omega,
        }
    }
}

impl BatPose for Bunt {
    fn at(&self, t: f64) -> BatKinematics {
        self.posed(t, (0.0, 0.0))
    }

    fn nominal_contact(&self) -> f64 {
        self.t_c
    }
}

/// Where he wants the ball to go, rad from straight ahead (positive toward first base): along a
/// line, away from the pitcher. `u` in 0..1 chooses the side.
pub fn wanted_spray(kind: BuntKind, bats: Hand, on: [bool; 3], u: f64) -> f64 {
    // The share toward third base [S: Statcast 2025, 294 fair bunts].
    let third = match (kind, on) {
        // The third baseman must field it, so that nobody waits at third.
        (_, [_, true, false]) => 0.70,
        // The first baseman holds the runner.
        (_, [true, false, _]) => 0.45,
        (_, [_, _, true]) => 0.40,
        _ if bats == Hand::Left => 0.60,
        _ => 0.70,
    };
    if u < third { -LINE_RAD } else { LINE_RAD }
}

/// How far from straight ahead he wants it [S: the two peaks of the same bunts at 42 degrees, less
/// 7 for the published spots, which lie that much too near the lines next to the tracked ones,
/// docs/calibration/2026-12-27-bunts.md].
const LINE_RAD: f64 = 35.0 * DEG;

#[cfg(test)]
mod tests {
    use super::*;

    const REACH: Reach = Reach {
        barrel: 0.71,
        cm: 0.57,
    };

    fn bunt(bats: Hand, kind: BuntKind, spray: f64) -> Bunt {
        let batter = BatterAttrs {
            bats,
            ..BatterAttrs::average_rhb()
        };
        let ball = Vec3::new(0.1, CONTACT_Y_M, 0.8);
        Bunt::plan(
            &batter,
            &SwingTemplate::default(),
            kind,
            REACH,
            ball,
            0.40,
            spray,
        )
    }

    #[test]
    fn the_barrel_meets_the_ball_above_his_hands_and_faces_the_line() {
        for bats in [Hand::Right, Hand::Left] {
            for spray in [-0.5, 0.5] {
                let b = bunt(bats, BuntKind::Sacrifice, spray);
                let at = b.at(0.40);
                let barrel = at.point(REACH.barrel);
                assert!((barrel - b.barrel).norm() < 1e-9);
                assert!(at.axis.z > 0.1, "the barrel is up");
                // The side of the bat that faces the pitcher points toward the wanted line.
                let n = Vec3::new(0.0, 1.0, 0.0).reject(at.axis);
                assert!(n.x * spray > 0.0, "{bats:?} {spray}: {n:?}");
            }
        }
    }

    #[test]
    fn his_bat_moves_without_jumps_and_as_fast_as_it_says() {
        for kind in [BuntKind::Sacrifice, BuntKind::ForHit] {
            for back in [None, Some(0.22)] {
                let b = Bunt {
                    t_back: back,
                    ..bunt(Hand::Left, kind, -0.5)
                };
                let h = 1e-5;
                for i in -70..60 {
                    let t = f64::from(i) * 0.01 + 0.0033;
                    let (p, q, k) = (b.at(t - h), b.at(t + h), b.at(t));
                    let moved = (q.point(REACH.cm) - p.point(REACH.cm)) * (0.5 / h);
                    let off = (moved - k.v_cm).norm();
                    assert!(off < 0.02, "{kind:?} {back:?} at {t}: {off}");
                }
            }
        }
    }

    #[test]
    fn he_takes_the_bat_home_when_he_stays() {
        for back in [None, Some(0.2)] {
            let b = Bunt {
                t_back: back,
                ..bunt(Hand::Right, BuntKind::Sacrifice, 0.5)
            };
            let [from, home] = b.goes_home();
            assert_eq!(b.at_and_home(from), b.at(from));
            let (first, last) = (b.at(-0.60), b.at_and_home(home));
            assert!(
                (first.knob - last.knob).norm() < 1e-9 && (first.axis - last.axis).norm() < 1e-9
            );
            let h = 1e-5;
            for i in 0..80 {
                let t = 0.0033 + f64::from(i) * 0.02;
                let [p, q] = [t - h, t + h].map(|t| b.at_and_home(t).point(REACH.cm));
                assert!(
                    ((q - p) * (0.5 / h) - b.at_and_home(t).v_cm).norm() < 0.02,
                    "at {t}"
                );
            }
        }
    }

    #[test]
    fn he_holds_the_bat_still_until_he_pushes() {
        for spray in [-0.5, 0.5] {
            let b = bunt(Hand::Right, BuntKind::Sacrifice, spray);
            for i in -30..28 {
                let v = b.at(f64::from(i) * 0.01).v_cm;
                assert!(v.norm() < 1.0, "{i}: {v:?}");
            }
        }
    }

    #[test]
    fn he_pulls_the_bat_back_from_a_ball() {
        let b = Bunt {
            t_back: Some(0.2),
            ..bunt(Hand::Right, BuntKind::Sacrifice, 0.5)
        };
        assert!(!b.offered());
        // The barrel is up, and behind the front of the plate.
        let barrel = b.at(0.40).point(REACH.barrel);
        assert!(
            barrel.y < 0.2 && barrel.z > b.at(0.2).point(REACH.barrel).z + 0.2,
            "{barrel:?}"
        );
    }
}
