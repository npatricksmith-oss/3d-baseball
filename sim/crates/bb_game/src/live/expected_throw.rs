//! What a runner or the third-base coach expects of a throw that has not been made yet: when
//! the fielder lets the ball go, from where, and how long it flies (agent-models §6.3, §6.4).
use super::*;

/// How far a man moving at `vel` goes on in `s` seconds while he pulls up as fast as he can
/// ([`BRAKE`], the one stopping law; agent-models §5.3), m.
pub(super) fn carry_on(vel: Vec3, s: f64) -> Vec3 {
    let v = m::hypot(vel.x, vel.y);
    if v < 1e-6 || s <= 0.0 {
        return Vec3::ZERO;
    }
    let s = s.min(v / BRAKE);
    Vec3::new(vel.x, vel.y, 0.0) * (s - 0.5 * BRAKE * s * s / v)
}

impl Sim<'_> {
    /// Runner `k`'s idea of the arm of fielder `by`: the fielder's own (scouting knows an arm),
    /// off by his own read error (agent-models §6.4; Gemini tag-up review P2-1; one draw per
    /// runner, fielder and play).
    pub(super) fn arm_read(&self, k: usize, by: usize) -> f64 {
        let sub = ARM_READ_SUB + by as u32;
        let err = rng(
            self.inp.seed,
            self.inp.play,
            self.r[k].id,
            Purpose::RunnerPerception,
            sub,
        )
        .truncated_normal(4.0);
        self.f[by].a.arm + ARM_READ_SIGMA_MPS * err
    }

    /// A throw to `base` by fielder `by`, who holds the ball, as seen from the bases: when he
    /// lets it go and how long it flies. The onlooker sees where the ball is, when it was
    /// caught and who has it: the position's grade-50 transfer, and `arm`. He also sees the
    /// fielder come through the catch toward that base, which adds to the throw (agent-models
    /// §5.5), and that he is still coming: the ball leaves from where he will have pulled up
    /// to (#130). And he sees whether a cutoff man stands in the throw.
    pub(super) fn held_throw_read(
        &self,
        by: usize,
        look: HolderLook,
        base: u8,
        arm: f64,
    ) -> (f64, f64) {
        let throws = self.f[by].a.throws;
        let release = look.release_time(self.t, base, FielderAttrs::average(by), throws);
        let from = look.pos + carry_on(self.f[by].vel, release - self.t);
        let to = base_pos(base) - from;
        let gain = if look.lunge_at.is_some() {
            0.0
        } else {
            throwing::momentum_gain_mps(look.motion, to)
        };
        let speed = arm * infield_share(by, look.pos, base) + gain / THROW_EFFORT;
        let cut = self.cut_seen(None, look.pos, base);
        (release, read_throw_time(speed, m::hypot(to.x, to.y), cut))
    }

    /// When and where an onlooker expects a loose ball to be picked up, by his read `pred` of
    /// it, and how the fielder will be moving then ([`Self::believed_field_intercept`]).
    pub(super) fn believed_pickup(&self, pred: &BallPath) -> Pickup {
        let Some((t, at)) = self.believed_field_intercept(pred) else {
            let end = pred.t_end();
            return Pickup {
                t: end + 1.0,
                at: pred.at(end).0,
                vel: Vec3::ZERO,
            };
        };
        let vel = if m::hypot(at.x, at.y) < INFIELD_R {
            Vec3::ZERO
        } else {
            self.believed_motion_at(t, at, pred.at(t).1)
        };
        Pickup { t, at, vel }
    }

    /// How the man who gets to a loose ball first will be moving when he takes it at `at` at
    /// time `t`, the ball then moving at `ball_vel`: on from the speed he is seen to have
    /// toward it, by the same legs as [`Self::believed_field_intercept`]. A slow ball that is
    /// not coming at him he gathers nearly at a stop (agent-models §5.2, the gather).
    fn believed_motion_at(&self, t: f64, at: Vec3, ball_vel: Vec3) -> Vec3 {
        let dt = t - self.t;
        let run = |fd: &Fielder| {
            let to = Vec3::new(at.x - fd.pos.x, at.y - fd.pos.y, 0.0);
            let d = to.norm();
            let toward = if d > 1e-6 { fd.vel.dot(to) / d } else { 0.0 };
            (to, d, toward)
        };
        let first = self
            .f
            .iter()
            .map(|fd| {
                let (_, d, v0) = run(fd);
                (fd, run_dist_from(dt, v0, TYPICAL_SPEED, 0.9) - d)
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let Some((fd, _)) = first else {
            return Vec3::ZERO;
        };
        let (to, d, v0) = run(fd);
        if d < REACH {
            // He is there: as he is moving now.
            return fd.vel;
        }
        let legs = TYPICAL_SPEED - (TYPICAL_SPEED - v0) * m::exp(-dt / 0.9);
        let speed = if gathers(fd.pos, at, ball_vel) {
            legs.min(GATHER_MPS)
        } else {
            legs
        };
        to * (speed.max(0.0) / d)
    }

    /// A throw to `base` by the man who is expected to pick a loose ball up: when he lets it go
    /// and how long it flies. A league-typical arm, what the outfielder's own run at the ball
    /// adds to it, and where that run takes him before he lets go (#130), as in
    /// [`Self::held_throw_read`].
    pub(super) fn loose_throw_read(&self, up: Pickup, base: u8) -> (f64, f64) {
        let wait = typical_pickup_s(up.at);
        let from = up.at + carry_on(up.vel, wait);
        let to = base_pos(base) - from;
        let gain = throwing::momentum_gain_mps(up.vel, to);
        let cut = self.cut_seen(None, up.at, base);
        (
            up.t + wait,
            typical_throw_time_with(gain, m::hypot(to.x, to.y), cut),
        )
    }
}

/// A loose ball's pickup as an onlooker expects it: when, where, and how the man who takes it
/// will be moving.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pickup {
    pub t: f64,
    pub at: Vec3,
    pub vel: Vec3,
}
