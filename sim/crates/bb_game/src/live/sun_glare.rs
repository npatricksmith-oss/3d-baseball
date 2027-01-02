//! A ball lost in the sun (agent-models §5.1, "Lost in the sun"; #148,
//! docs/calibration/2026-12-25-lost-in-the-sun.md).
//!
//! Sunlight scatters inside the eye and lays a veil of light over what stands near the sun, the
//! brighter the nearer to it. The veil washes out the ball's contrast with the sky, and a small,
//! far ball needs the most contrast to be seen. While it is washed out the man gets no looks: his
//! track runs on by his own physics and his doubt grows, so his run, his call and his catch
//! follow from what he last saw.
use super::*;
use bb_math::units::DEG;

/// Sunlight at the eye with the sun clear of cloud, lx [SOURCED: about 100,000 to 120,000 lx].
const SUN_LUX: f64 = 1.0e5;
/// The veil's luminance for each lux at the eye, 1° from the sun, cd/m²; it falls with the square
/// of the angle [SOURCED: the Stiles–Holladay law of disability glare, CIE 146:2002, 1° to 30°].
const VEIL: f64 = 10.0;
/// How bright a clear day sky is, cd/m² [SOURCED: 7,000 to 8,000 on average].
const SKY_CD: f64 = 7000.0;
/// The ball's own contrast with that sky with no glare [E]: near the sun he sees its shaded side.
const BALL_CONTRAST: f64 = 0.5;
/// How many times the laboratory's least contrast a man on the run needs to find the ball [E,
/// fitted to MLB's catches by how near the ball came to the sun].
const FIELD_FACTOR: f64 = 13.0;
/// Past this angle the sun hides nothing, degrees (a bound that saves work).
const FAR_DEG: f64 = 40.0;
/// Sight lost for less than this just before the catch costs nothing: his glove is on its way
/// already, s [E: the delay from eye to hand, 0.1 to 0.2 s].
pub(super) const HAND_DELAY_S: f64 = 0.12;

/// What a man can see of the ball in the sun.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Glare {
    /// Since when he has not seen it.
    pub lost: Option<f64>,
    /// When he last found it again.
    pub found: Option<f64>,
    /// The longest he has been without it.
    pub longest: f64,
}

/// The least contrast a man can see against a daylight background of `b` cd/m², for a disc that
/// fills `a` steradians [SOURCED: Blackwell's 1946 thresholds as fitted by Crumey 2014, MNRAS
/// 442:2600, Eqs. 24, 27, 36, 38, 41 and 42].
fn least_contrast(b: f64, a: f64) -> f64 {
    let r = 1.772e-4 * m::pow(b, -0.25) + 7.167e-5;
    let (small, large) = (r * r / a, 2.720e-3);
    let q = 1.146 - 0.0885 * m::ln(b) / core::f64::consts::LN_10;
    m::pow(m::pow(small, q) + m::pow(large, q), 1.0 / q)
}

/// Whether the sun (a unit vector toward it) hides the ball from an eye.
pub(super) fn hides(sun: Vec3, eye: Vec3, ball: Vec3, radius: f64) -> bool {
    let to = ball - eye;
    let d = to.norm().max(2.0 * radius);
    let cos = to.dot(sun) / d;
    if cos < m::cos(FAR_DEG * DEG) {
        return false;
    }
    let off = (m::acos(cos.clamp(-1.0, 1.0)) / DEG).max(0.25);
    let behind = SKY_CD + VEIL * SUN_LUX / (off * off);
    let size = core::f64::consts::PI * (radius / d) * (radius / d);
    BALL_CONTRAST * SKY_CD / behind < FIELD_FACTOR * least_contrast(behind, size)
}

impl Glare {
    fn see(&mut self, t: f64, hidden: bool) {
        match (self.lost, hidden) {
            (None, true) => self.lost = Some(t),
            (Some(from), true) => self.longest = self.longest.max(t - from),
            (Some(_), false) => (self.lost, self.found) = (None, Some(t)),
            (None, false) => {}
        }
    }

    /// For how long he has seen the ball's flight when it comes to his glove at `t`, given that
    /// it has been on its present path for `view` (agent-models §5.4).
    fn view(&self, t: f64, view: f64) -> f64 {
        let end = self.lost.unwrap_or(t);
        if t - end > HAND_DELAY_S {
            return 0.0;
        }
        self.found.map_or(view, |f| view.min(end - f))
    }
}

impl Sim<'_> {
    /// Who has lost sight of a ball in the air this tick. A man sees it leave the bat: only one
    /// who has had a look can lose it.
    pub(super) fn sun_looks(&mut self) {
        let Some(sun) = self.inp.sun else { return };
        let (b, _) = self.ball_at(self.t);
        let radius = self.inp.env.ball.radius;
        let up = self.ball_still_up();
        for fd in &mut self.f {
            let eye = fd.pos + Vec3::new(0.0, 0.0, EYE_H);
            let hidden = up
                && fd
                    .track
                    .is_some_and(|tr| tr.ball == self.ball_gen && tr.looks > 0)
                && hides(sun, eye, b, radius);
            fd.glare.see(self.t, hidden);
        }
        if !up && !self.down_in_sun {
            self.down_in_sun = true;
            let far = |fd: &Fielder| m::hypot(fd.pos.x - b.x, fd.pos.y - b.y);
            self.out.sun_in_eyes = self
                .f
                .iter()
                .min_by(|p, q| far(p).total_cmp(&far(q)))
                .filter(|fd| fd.glare.longest > HAND_DELAY_S)
                .map(|fd| (self.t, fd.id));
        }
    }

    /// How long fielder `i` has watched the ball's flight as it comes to his glove, s, and how far
    /// his glove goes from it because he goes by where he believes it is (lost in the sun, or off
    /// a bad hop), m (across the ball's
    /// path: level, then up). A man who sees it all the way has no such error.
    pub(super) fn glove_sight(&self, i: usize) -> (f64, [f64; 2]) {
        let view = self.view_time(self.t);
        let g = &self.f[i].glare;
        if !self.ball_still_up() {
            return (view, self.bad_hop(i));
        }
        if (g.lost, g.found) == (None, None) {
            return (view, [0.0; 2]);
        }
        let seen = g.view(self.t, view);
        let Some(tr) = self.track_now(i) else {
            return (seen, [0.0; 2]);
        };
        let (b, bv) = self.ball_at(self.t);
        let (_, _, level, up) = sight_frame(b, b + bv);
        let off = tr.r() - b;
        let by_belief = phi((VIEW_NEED_S - seen) / VIEW_SPREAD_S);
        (seen, [off.dot(level) * by_belief, off.dot(up) * by_belief])
    }
}

/// The fielder who lost a fly ball in the sun, and when it came down: the sun hid it from the man
/// nearest to it, no one caught it, and the same play without the sun is a catch. What the play
/// is called, nothing more. `before` is the rules' state when the ball was hit.
pub fn lost_in_sun(
    inp: &LiveInput,
    before: &RulesState,
    out: &LiveOutput,
) -> Option<(f64, AgentId)> {
    lost_in_sun_with(inp, before, out, Physical::default())
}

/// [`lost_in_sun`] for a play with physical players: the play without the
/// sun has the same players, so the sun is the only thing that differs.
pub fn lost_in_sun_with(
    inp: &LiveInput,
    before: &RulesState,
    out: &LiveOutput,
    physical: Physical,
) -> Option<(f64, AgentId)> {
    let caught = |o: &LiveOutput| o.events.iter().any(|e| matches!(e, Event::Catch { .. }));
    let who = out.sun_in_eyes.filter(|_| !caught(out))?;
    let shaded = LiveInput {
        sun: None,
        record: false,
        ..inp.clone()
    };
    first_base_trace::without_capture(|| {
        caught(&simulate_game_play(&shaded, &mut before.clone(), physical))
    })
    .then_some(who)
}
