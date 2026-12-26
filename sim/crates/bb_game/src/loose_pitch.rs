//! A pitch that gets away from the catcher, and the runners who read it (#491; agent-models §4,
//! "Pitches that get away"; docs/calibration/2026-12-26-pitches-that-get-away.md).
//!
//! The pitch flies and bounces by the world's physics. The catcher kneels in the middle and
//! puts his body in front of a ball in the dirt. It hits him and kicks off, or it goes by him
//! to the backstop; he gets up and runs it down. A runner on his secondary lead sees the ball
//! come loose, and goes when he expects to beat the throw.

use bb_agents::motor::TRUNC_SIGMA;
use bb_agents::running::ShuffleParams;
use bb_math::{KeyedRng, Purpose, RngKey, Vec3, m};
use bb_physics::ground::{Field, batted_path};
use bb_physics::{BallState, FlightEnv};

use crate::play::{FielderAttrs, base_pos, run_dist, run_time};

/// Number of the catcher's own draws among a play's `GlovePlacement` draws.
const CATCHER_SUB: u32 = 491;
/// Number of a runner's draw of his read among his `RunnerPerception` draws.
const READ_SUB: u32 = 491;

/// From the ball in his hand to the start of his throw, s [E]: he stands bent over it.
pub const BEND_S: f64 = 0.26;
/// The catcher's own tag at home, from the ball in his hand to the glove down, without his run,
/// s [E]: he turns with the ball and dives or reaches.
pub const OWN_TAG_S: f64 = 0.5;
/// Where the pitcher waits for a throw to home plate, m [E]: in front of it, out of the runner's way.
pub const PITCHER_WAITS: Vec3 = Vec3::new(0.7, 1.6, 0.0);
/// How hard he slows down to stop there, m/s² [E].
const PITCHER_BRAKES: f64 = 3.5;
/// Nobody throws at a runner who will be there this much before the tag, s [E].
pub const FAR_AHEAD_S: f64 = 0.3;

/// The pitcher's run from `spot` to where he waits when no throw comes: he starts at `go`, and
/// slows down to stop there.
pub fn pitcher_comes_in(spot: Vec3, a: &FielderAttrs, go: f64) -> Vec<(f64, Vec3)> {
    const DT: f64 = 0.05;
    let way = PITCHER_WAITS - spot;
    let (far, dir) = (way.norm(), way.normalized());
    let mut track = vec![(go, spot)];
    let (mut t, mut gone, mut v) = (go, 0.0, 0.0_f64);
    while far - gone > 0.02 && track.len() < crate::live::MAX_TRACK_SAMPLES {
        v = (v + (a.speed - v) * DT / a.tau_a).min(m::sqrt(2.0 * PITCHER_BRAKES * (far - gone)));
        gone = (gone + v * DT).min(far);
        t += DT;
        track.push((t, spot + dir * gone));
    }
    track
}

/// The catcher's part. Fitted to how often runners advanced on 72,596 pitches of 2024 that
/// were not hit, by where the ball bounced or crossed the plate [S, `loose_pitch_fit`]. What
/// is fitted is marked (f); the other values are [E].
#[derive(Clone, Copy, Debug)]
pub struct CatcherParams {
    /// How far in front of where he stands the ball meets his body, m.
    pub front_m: f64,
    /// Half the width that he covers in front of a ball in the dirt, with his slide, m (f).
    pub block_half_m: f64,
    /// The height of a hop that he still smothers, m.
    pub block_top_m: f64,
    /// How far off the ball is from where he expects its hop, for each metre it goes after the
    /// bounce, σ (f).
    pub hop_sigma: f64,
    /// How far off its hop can be, m, for him to take it clean or to smother it (f).
    pub clean_m: f64,
    /// The share of its speed that the ball keeps off his body: the median (f), and the spread of
    /// its logarithm (f).
    pub kick: f64,
    pub kick_log_sigma: f64,
    /// The spread of the direction it kicks off to, rad: straight out in front is 0.
    pub kick_angle: f64,
    /// How far to the side, and up, his glove goes for a pitch in the air, m (f).
    pub glove_side_m: f64,
    pub glove_top_m: f64,
    /// The spread of that reach from pitch to pitch, m (f).
    pub glove_sigma_m: f64,
    /// How often he drops a pitch that comes to the middle of his body (f). Twice as often if it
    /// comes `drop_side_m` to the side, and with the square of that.
    pub drop: f64,
    pub drop_side_m: f64,
    /// The share of its speed that a ball keeps that goes by off the edge of his glove.
    pub glance: f64,
    /// From the block to his first step after the ball, and the same when it is behind him, s.
    pub up_s: f64,
    pub turn_s: f64,
    /// A ball that he has again this soon did not get away, s: he smothers it.
    pub smother_s: f64,
}

impl Default for CatcherParams {
    fn default() -> Self {
        Self {
            front_m: 0.35,
            block_half_m: 1.1,
            block_top_m: 1.3,
            hop_sigma: 0.17,
            clean_m: 0.14,
            kick: 0.12,
            kick_log_sigma: 0.6,
            kick_angle: 0.9,
            glove_side_m: 1.15,
            glove_top_m: 1.9,
            glove_sigma_m: 0.16,
            drop: 0.003,
            drop_side_m: 0.35,
            glance: 0.7,
            up_s: 0.35,
            turn_s: 0.6,
            smother_s: 0.7,
        }
    }
}

/// The ball loose, and the catcher after it. Times are from the release, s.
#[derive(Clone, Debug)]
pub struct LoosePitch {
    /// When it left him or went by him.
    pub t_loose: f64,
    /// It went by him to the backstop. Otherwise it kicked off his body.
    pub by_him: bool,
    /// It bounced before it came to him.
    pub bounced: bool,
    /// Where it was as it came loose, m.
    pub came: Vec3,
    /// When he has it again, and where he then stands.
    pub t_got: f64,
    pub at: Vec3,
    /// The ball from its bounce (or from just before his glove) until he has it, and his own
    /// way to it.
    pub ball: Vec<(f64, Vec3)>,
    pub track: Vec<(f64, Vec3)>,
}

impl LoosePitch {
    /// When the catcher himself can have the ball down at home plate.
    pub fn own_tag(&self, catcher: &FielderAttrs) -> f64 {
        let run = (self.at.norm() - catcher.throw_choice.tag_reach_m).max(0.0);
        self.t_got + OWN_TAG_S + run_time(run, catcher.speed, catcher.tau_a)
    }

    /// OBR 9.13(a), (b): a pitch that he could hold with ordinary effort is a passed ball. That
    /// is one in the air near the middle, from the knees to the chest [S: the scorers of 2024
    /// called 54 of 64 there passed balls, and 27 of 579 elsewhere]. All others are wild pitches.
    pub fn charged(&self) -> bb_rules::Loose {
        let easy = self.came.x.abs() < 0.5 && (0.37..1.22).contains(&self.came.z);
        if easy && !self.bounced { bb_rules::Loose::PassedBall } else { bb_rules::Loose::WildPitch }
    }
}

/// The pitch and the man who catches it.
pub struct Receiving<'a> {
    pub env: &'a FlightEnv,
    pub field: &'a Field,
    pub seed: u64,
    pub play: u32,
    pub catcher: u16,
    pub attrs: FielderAttrs,
    pub pos: Vec3,
}

impl Receiving<'_> {
    fn rng(&self) -> KeyedRng {
        KeyedRng::new(RngKey {
            game_seed: self.seed,
            play_index: self.play,
            agent_id: self.catcher,
            purpose: Purpose::GlovePlacement,
            sub_index: CATCHER_SUB,
        })
    }

    /// What becomes of a pitch in state `s0` at `t0` that nobody hits. None: he holds or
    /// smothers it.
    pub fn gets_away(&self, s0: BallState, t0: f64, p: &CatcherParams) -> Option<LoosePitch> {
        let mut r = self.rng();
        let mut z = || r.truncated_normal(TRUNC_SIGMA);
        let hop = (z(), z());
        let (kick, angle, glove, up) = (z(), z(), z(), z());
        let sure = r.uniform();
        let front = self.pos.y + p.front_m;
        let free = batted_path(self.env, self.field, s0, t0, |_, _| (0.0, 0.0));
        let mut t_loose = t0;
        while free.at(t_loose).0.y > front {
            t_loose += 0.002;
            if t_loose >= free.t_end() {
                return None;
            }
        }
        let (at, v) = free.at(t_loose);
        let bounce = free.bounces.first().filter(|b| b.0 < t_loose);
        let (by_him, kicked) = match bounce {
            Some(&(_, _, y)) => {
                let off = p.hop_sigma * (y - front);
                let by = (at.x + off * hop.0).abs() > p.block_half_m || at.z + off * hop.1 > p.block_top_m;
                (by, !by && off * m::hypot(hop.0, hop.1) > p.clean_m)
            }
            None => {
                let past = (at.x.abs() - p.glove_side_m).max(at.z - p.glove_top_m);
                let aside = at.x / p.drop_side_m;
                (past + p.glove_sigma_m * glove > 0.0, sure < p.drop * (1.0 + aside * aside))
            }
        };
        if !by_him && !kicked {
            return None;
        }
        let start = if by_him {
            BallState { r: at, v: v * p.glance, w: Vec3::ZERO }
        } else {
            let speed = v.norm() * p.kick * m::exp(p.kick_log_sigma * kick);
            // Off his right side it goes to his right, off his left side to his left.
            let way = p.kick_angle * (angle + at.x / p.block_half_m);
            let out = Vec3::new(m::sin(way), m::cos(way), 0.25 * up);
            BallState { r: Vec3::new(at.x, at.y, at.z.max(self.env.ball.radius)), v: out * speed, w: Vec3::ZERO }
        };
        let path = batted_path(self.env, self.field, start, t_loose, |_, _| (0.0, 0.0));
        let go = t_loose + if by_him { p.turn_s } else { p.up_s };
        let reach = self.attrs.throw_choice.tag_reach_m;
        // From its bounce, or from just before his glove.
        let mut ball = Vec::new();
        let mut t = bounce.map_or(t_loose - 0.02, |b| b.0);
        while t < t_loose - 1e-9 {
            ball.push((t, free.at(t).0));
            t += 0.01;
        }
        t = t_loose;
        let to_ball = loop {
            let b = path.at(t.min(path.t_end())).0;
            ball.push((t, b));
            let to = Vec3::new(b.x - self.pos.x, b.y - self.pos.y, 0.0);
            let far = (to.norm() - reach).max(0.0);
            if t >= go && b.z < 1.5 && far <= run_dist(t - go, self.attrs.speed, self.attrs.tau_a)
                || ball.len() >= crate::live::MAX_TRACK_SAMPLES
            {
                break to.normalized() * far;
            }
            t += 0.01;
        };
        if t - t_loose < p.smother_s {
            return None;
        }
        let far = to_ball.norm();
        let mut track = vec![(0.0, self.pos), (go, self.pos)];
        let mut u = go + 0.05;
        while u < t - 1e-9 {
            let d = run_dist(u - go, self.attrs.speed, self.attrs.tau_a).min(far);
            track.push((u, self.pos + to_ball.normalized() * d));
            u += 0.05;
        }
        track.push((t, self.pos + to_ball));
        Some(LoosePitch {
            t_loose,
            by_him,
            bounced: bounce.is_some(),
            came: at,
            t_got: t,
            at: self.pos + to_ball,
            ball,
            track,
        })
    }
}

/// How a runner decides on a ball that got away [E]: like his other reads (agent-models §6.2).
#[derive(Clone, Copy, Debug)]
pub struct LooseReadParams {
    /// From the ball coming loose to his first step, s.
    pub react_s: f64,
    /// How far off his picture of the race is, σ, s.
    pub sigma_s: f64,
    /// How much earlier than the tag he wants to be there, s (f): big leaguers are put out on 3%
    /// of the wild pitches and passed balls that they go on.
    pub spare_s: f64,
    /// From the ball in the catcher's hand to his release, s: his usual exchange after
    /// [`BEND_S`].
    pub throw_s: f64,
    /// The tag, s.
    pub tag_s: f64,
}

impl Default for LooseReadParams {
    fn default() -> Self {
        Self { react_s: 0.3, sigma_s: 0.2, spare_s: 0.4, throw_s: 0.9, tag_s: 0.35 }
    }
}

/// A runner on his secondary lead.
pub struct Reader<'a> {
    pub id: u16,
    pub from: u8,
    /// His primary lead as base-path coordinate from home, m, and his moves on the pitch.
    pub primary_s: f64,
    pub shuffle: &'a ShuffleParams,
    pub v_max: f64,
    pub tau: f64,
}

impl Reader<'_> {
    /// Whether he goes on the loose ball.
    pub fn goes(&self, r: &Receiving, loose: &LoosePitch, pitcher: Vec3, p: &LooseReadParams) -> bool {
        let mut z = KeyedRng::new(RngKey {
            game_seed: r.seed,
            play_index: r.play,
            agent_id: self.id,
            purpose: Purpose::RunnerPerception,
            sub_index: READ_SUB,
        });
        let seen = p.sigma_s * z.truncated_normal(TRUNC_SIGMA);
        self.margin(r, loose, pitcher, loose.t_loose + p.react_s, p) + seen > p.spare_s
    }

    /// When the throw to the next base can put a tag down there.
    fn throw_tag(&self, r: &Receiving, loose: &LoosePitch, pitcher: Vec3, p: &LooseReadParams) -> f64 {
        let bag = base_pos(self.from + 1);
        let throw = (bag - loose.at).norm() / (0.93 * r.attrs.arm);
        let mut ball = loose.t_got + p.throw_s + throw;
        if self.from == 3 {
            // The pitcher covers home.
            let start = loose.t_loose + crate::play::IF_REACTION_S;
            ball = ball.max(start + run_time((bag - pitcher).norm(), r.attrs.speed, r.attrs.tau_a));
        }
        ball + p.tag_s
    }

    /// Whether the catcher does better to run back to home plate with the ball than to throw it.
    pub fn catcher_keeps(&self, r: &Receiving, loose: &LoosePitch, pitcher: Vec3, p: &LooseReadParams) -> bool {
        self.from == 3 && loose.own_tag(&r.attrs) <= self.throw_tag(r, loose, pitcher, p)
    }

    /// By how much he beats the tag at the next base, s, if he breaks for it at `go`.
    pub fn margin(&self, r: &Receiving, loose: &LoosePitch, pitcher: Vec3, go: f64, p: &LooseReadParams) -> f64 {
        let sh = ShuffleParams { steal_go_s: go, ..*self.shuffle };
        let there = crate::steal::touch_time(self.from, self.primary_s, &sh, self.v_max, self.tau, false);
        let mut tag = self.throw_tag(r, loose, pitcher, p);
        if self.from == 3 {
            tag = tag.min(loose.own_tag(&r.attrs));
        }
        tag - there
    }
}
