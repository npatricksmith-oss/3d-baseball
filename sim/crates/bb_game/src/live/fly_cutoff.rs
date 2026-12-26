//! The cutoff man home on a fly an outfielder will take with a runner on third (agent-models
//! §5.7; #153). He used to wait for the catch, so on a quick throw home he was still running to
//! his spot. The runner may tag up and score, so the corner infielder now goes to his spot while
//! the ball is in the air. If it drops in after all, the job on a single is the same.
use super::*;

impl Sim<'_> {
    /// The cutoff home for corner man `c` while the ball is up: with a runner on third and fewer
    /// than two out, on a ball an outfielder is known to be going for, when `c` is the cutoff man
    /// for that outfielder, has no play on it himself, and by his own read it comes down where a
    /// throw goes home through the cutoff man (`relay_depth_m`; from deeper the relay man goes
    /// out). The base, and his spot on the line from there.
    pub(super) fn fly_cutoff(&self, c: usize) -> Option<(u8, Vec3)> {
        if !(c == 2 || c == 4)
            || self.st.outs >= 2
            || !matches!(self.ball, Ball::Free { .. })
            || !self.ball_still_up()
        {
            return None;
        }
        let on_third = |r: &Runner| r.start == 3 && !r.out && !r.scored;
        if !self.r.iter().any(on_third) {
            return None;
        }
        let of = self.lead().filter(|&l| l >= 6)?;
        let fd = &self.f[c];
        if self.home_cutoff_man(of) != c || fd.role == Role::Chase || fd.read_ball != self.ball_gen
        {
            return None;
        }
        let (land, x, y) = fd.belief.as_ref()?.first_bounce()?;
        let depth = m::hypot(x, y);
        let out = fd.role == Role::Relay(4);
        // Once out he stays out through small changes in his read.
        let deepest =
            relay_depth::relay_depth_m(self.f[of].a.arm) + if out { PAST_OF_M } else { 0.0 };
        let own_play = fd.t_int.is_finite()
            && (fd.t_int < land || m::hypot(fd.int_pt.x, fd.int_pt.y) <= INFIELD_BREAK_R);
        if !(RELAY_FROM_M..=deepest).contains(&depth)
            || (!out && own_play)
            || !self.infield_lets_go(c, 4)
        {
            return None;
        }
        Some((4, Self::relay_spot(Vec3::new(x, y, 0.0), 4, false)))
    }
}
