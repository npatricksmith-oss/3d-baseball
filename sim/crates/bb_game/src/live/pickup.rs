//! How a man picks a ball up off the ground (agent-models §5.4, "The pickup";
//! docs/calibration/2026-12-26-fielding-techniques.md): on the run, with the bare
//! hand, or safely; and the body that he keeps behind the ball.
use super::*;

/// How much harder it is to place the glove on a ball on the ground for every m/s that he runs
/// faster than under control [E, fitted: how many slow ground balls MLB's infielders do not turn
/// into an out when they must charge them, 2024].
const K_RUN: f64 = 0.04;
/// The same for the bare hand, whatever his speed: it is smaller than a glove [E, fitted: third basemen get an out
/// on 38% of the balls that they try barehanded, Sports Info Solutions 2013-19].
const K_BARE: f64 = 1.3;
/// Only a ball that has nearly died does he pick up with the bare hand, m/s [E].
const BARE_BALL_MPS: f64 = 7.0;
/// He bends to it with the bare hand only while he is running at this speed or more, m/s [E]:
/// slower, he has the glove down in time.
const BARE_RUN_MPS: f64 = 3.0;

/// A throw that would beat him by this much holds a runner where he is, s [E].
const HOLD_MARGIN_S: f64 = 0.8;

/// Half the width of a man bent over behind the ball, m [E].
const TRUNK_HALF_M: f64 = 0.25;
/// Under this height a ball goes through between his legs, m [E].
const LEGS_Z: f64 = 0.15;
/// Over this one it clears his shoulder, m [E].
const SHOULDER_Z: f64 = 1.3;
/// How much of its speed a ball keeps off his chest, and along it [E: he smothers it].
const TRUNK_E_N: f64 = 0.15;
const TRUNK_KEEP: f64 = 0.4;

impl Sim<'_> {
    /// Whether fielder `i` goes for the batted or loose ball that he can take now with his bare
    /// hand, and how much harder it is for him than a ball that rolls to a man set in front of it
    /// (added to `glove_sigma_mult`).
    pub(super) fn pickup(&self, i: usize) -> (bool, f64) {
        if !matches!(self.ball, Ball::Free { .. }) || self.ball_still_up() || self.hop.is_some() {
            return (false, 0.0);
        }
        let speed = self.f[i].vel.norm();
        let (_, bv) = self.ball_at(self.t);
        let bare = self.goes_bare_handed(i, m::hypot(bv.x, bv.y), speed);
        let run = K_RUN * (speed - CONTROL_MPS).max(0.0);
        (bare, if bare { run + K_BARE } else { run })
    }

    /// An infielder on the run at a ball that has nearly died uses his bare hand when he believes
    /// that only a hurried throw can still get an out: from his glove he would be too late at
    /// every base with a force, and with his bare hand not at all of them. With no out left to
    /// get, he picks the ball up with his glove.
    fn goes_bare_handed(&self, i: usize, ball: f64, speed: f64) -> bool {
        if i >= 6 || ball > BARE_BALL_MPS || speed < BARE_RUN_MPS || self.f[i].dove {
            return false;
        }
        if self.foul_if_touched() {
            return false;
        }
        let fd = &self.f[i];
        // By how much his throw beats the runner who must go to base `b`, from his glove once he
        // is set, and in a hurry on the run.
        let margins = |b: u8| {
            let runner = self
                .r
                .iter()
                .find(|r| r.start + 1 == b && !r.out && !r.scored)?;
            let there = runner_eta_to(runner.s, b, runner.v);
            let to = base_pos(b) - fd.pos;
            let flight = to.norm() / (THROW_EFFORT * fd.a.arm);
            let set = fd.a.transfer + throwing::footwork_s(fd.vel, to, false) + flight;
            Some((there - set, there - fd.a.transfer_quick - flight))
        };
        let mut chance = false;
        for (set, hurried) in (1..=4u8)
            .filter(|&b| self.force_pending_at(b))
            .filter_map(margins)
        {
            if set >= SAFE_MARGIN_S {
                return false;
            }
            chance |= hurried > -SAFE_MARGIN_S;
        }
        chance
    }

    /// Whether the batted ball is in foul ground and not yet fair, so that a man who touches it
    /// there makes it foul: everybody sees the lines.
    fn foul_if_touched(&self) -> bool {
        let (b, _) = self.ball_at(self.t);
        matches!(&self.st.play, PlayState::Live(lp) if lp.fair == bb_rules::FairFoul::Pending)
            && !Field::fair(b.x, b.y)
    }

    /// When an outfielder's throw to base `b` must be ready to leave for him to have time in hand:
    /// no runner on his way there would try for it. Then he plays the ball safely, his body behind
    /// it; with a runner to stop he charges it.
    pub(super) fn safe_deadline(&self, i: usize, st: &Fielder, b: u8) -> f64 {
        let behind = |r: &&Runner| !r.out && !r.scored && r.s < f64::from(b) * BASE_L;
        let next = self
            .r
            .iter()
            .filter(behind)
            .max_by(|a, b| a.s.total_cmp(&b.s));
        next.map_or(f64::INFINITY, |r| {
            let tag = self.f[self.receiver_for(i, b)].a.tag_apply_s;
            self.t + runner_eta_to(r.s, b, r.v) - st.a.transfer - tag - HOLD_MARGIN_S
        })
    }

    /// A ball that got by the glove of a man who is behind it, or came off it, hits his body and
    /// drops in front of him.
    pub(super) fn body_stops(&mut self) {
        let Ball::Free { .. } = self.ball else { return };
        let (b, bv) = self.ball_at(self.t);
        if !(LEGS_Z..=SHOULDER_Z).contains(&b.z) {
            return;
        }
        let Some(fd) = self.f.iter().find(|fd| {
            // Only a man who has just missed it; on the ground he is no wall.
            let rel = Vec3::new(bv.x - fd.vel.x, bv.y - fd.vel.y, 0.0);
            let closing = rel.norm();
            let to_him = Vec3::new(fd.pos.x - b.x, fd.pos.y - b.y, 0.0);
            let front = to_him.dot(rel) / closing.max(1e-9);
            let side = m::sqrt((to_him.dot(to_him) - front * front).max(0.0));
            self.t < fd.blocked_until
                && !(fd.dove && self.t < fd.ready_at)
                && closing > LUNGE_MIN_MPS
                && (0.0..=TRUNK_HALF_M.max(closing * DT)).contains(&front)
                && side <= TRUNK_HALF_M
        }) else {
            return;
        };
        let (vel, rel) = (fd.vel, bv - fd.vel);
        let n = Vec3::new(rel.x, rel.y, 0.0).normalized();
        let into = n * rel.dot(n);
        let off = vel + into * -TRUNK_E_N + (rel - into) * TRUNK_KEEP;
        if self.caught_at.is_none() {
            let on_ground = b.z <= self.inp.env.ball.radius + ON_GROUND_TOL_M;
            self.emit(Input::BallTouched {
                t: self.t,
                what: Touch::Fielder {
                    x: b.x,
                    y: b.y,
                    on_ground,
                },
            });
        }
        self.set_free(BallState {
            r: b,
            v: off,
            w: Vec3::ZERO,
        });
    }
}
