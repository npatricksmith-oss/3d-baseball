//! An outfielder under an open fly ball, with his own body (Phase 5, issue 857).
//! His read, his feet and his moving glove decide the catch. Opt-in: with no
//! [`Config`] nothing here runs. Recorded positions are metres relative to
//! first base in world axes, as at first base. Times are seconds on the pitch
//! clock. Only the frame history is optional. No player sees it.
//!
//! What stays with the ordinary fielding model, and is counted in
//! [`Evidence::handed_back`]: a ball near a wall, a dive, a ball he keeps
//! after though he is short of it, a ball his read has down before he can be
//! there, and any ball that has come off a glove.
//!
//! The results and the known gaps are in
//! docs/calibration/2027-01-02-outfield-fly.md. The ball is tested against
//! his glove opening only: in this mode it cannot hit his body.

use super::first_base_contact::{self as contact, Gloved, Hit, Kind};
use super::*;
use crate::body::{
    Pose, Skeleton, geometry,
    locomotion::{Locomotion, Stance},
    receiver::{Aim, Reach},
};
use bb_math::units::{DEG, G};
use std::collections::VecDeque;

/// Which parts of the physical outfielder are on. The default is the opt-in
/// game mode. The other settings exist to measure each part alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Config {
    /// He holds his first step along his line of sight to the ball until he
    /// can see its angle bend. Measured and not used: he sees it too late
    /// (docs/calibration/2027-01-02-outfield-fly.md).
    pub optical: bool,
    /// Keep the fitted in-line speed loss (`line_loss`) for the whole chase.
    pub line_loss: bool,
    /// Keep the fitted in-line speed loss only until he sees the bend: the
    /// changing angle says when his doubt about the ball's depth ends.
    pub caution: bool,
    /// Keep the pace of an easy fly (`easy_fly`).
    pub pacing: bool,
    /// His planted foot, his balance and his hips limit each step.
    pub body: bool,
    /// His moving glove decides possession.
    pub glove: bool,
    /// He sees the bend once the angle's rate has changed by this many
    /// percent of itself ([`BEND_WEBER_PCT`], the laboratory's figure). Any
    /// other value is an experiment and is reported as one.
    pub weber_pct: u8,
    /// Below that he commits in proportion to how much of it he sees,
    /// instead of holding until he sees all of it.
    pub soft: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            optical: false,
            line_loss: false,
            caution: true,
            pacing: true,
            body: true,
            glove: true,
            weber_pct: BEND_WEBER_PCT,
            soft: false,
        }
    }
}

impl Config {
    /// `optical`, `line-loss`, `caution`, `pacing`, `body`, `glove` and
    /// `soft`, each with an optional leading `no-`, and `weber=N` (percent),
    /// separated by commas, applied to the default.
    pub fn parse(text: &str) -> Option<Self> {
        let mut c = Self::default();
        for word in text.split(',').map(str::trim).filter(|w| !w.is_empty()) {
            let (on, name) = match word.strip_prefix("no-") {
                Some(name) => (false, name),
                None => (true, word),
            };
            match name {
                "optical" => c.optical = on,
                "line-loss" => c.line_loss = on,
                "caution" => c.caution = on,
                "pacing" => c.pacing = on,
                "body" => c.body = on,
                "glove" => c.glove = on,
                "soft" => c.soft = on,
                _ if name.starts_with("weber=") => c.weber_pct = name[6..].parse().ok()?,
                "default" => {}
                _ => return None,
            }
        }
        Some(c)
    }
}

/// Why the ordinary fielding model took a chase back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handback {
    /// The ball or the man came within [`WALL_MARGIN_M`] of a wall.
    Wall,
    /// His read said only a dive gets the ball.
    Dive,
    /// He kept after a ball his read had him short of.
    LongShot,
    /// His read had the ball down before he could be there: he plays the hop.
    Hop,
    /// His read changed in the tick the ball reached him, and the ordinary
    /// reach test took it.
    Late,
}

/// What happened to one outfielder, measured in the live tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Evidence {
    /// First and latest tick his own body ran the chase.
    pub engaged: Option<(f64, f64)>,
    /// When he first saw the ball's angle bend, and which way: negative, it
    /// comes down in front of him.
    pub bend_seen: Option<(f64, f64)>,
    /// When his glove first went to the ball.
    pub reach_from: Option<f64>,
    pub hit: Option<Hit>,
    /// Control, after the glove closed on a pocket entry.
    pub control: Option<f64>,
    /// The ball went by his raised glove untouched: when it was nearest and
    /// how far from the middle of the pocket, m.
    pub missed: Option<(f64, f64)>,
    pub handed_back: Option<(f64, Handback)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub t: f64,
    pub root: Vec3,
    pub velocity: Vec3,
    pub stance: Stance,
    /// A failed solve supplies no evidence of glove contact.
    pub pose: Option<Pose>,
    /// Present only while his glove is going to the ball.
    pub glove_normal: Option<Vec3>,
    pub ball: Vec3,
    pub in_pocket: bool,
    pub engaged: bool,
    /// The sun did not hide the ball from him at this tick.
    pub sees: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ManTrack {
    pub id: AgentId,
    pub height: f64,
    pub throws: bb_observe::Hand,
    pub evidence: Evidence,
    pub ticks: usize,
    pub missing_poses: usize,
    /// Empty with recording off.
    pub frames: Vec<Frame>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub geometry_version: u16,
    pub ball_radius: f64,
    pub origin: Vec3,
    pub config: Config,
    /// Left, centre and right fielder.
    pub men: Vec<ManTrack>,
}

/// From this near a wall the ordinary model plays the ball, m [E: outside
/// the zone where a fielder leaps at the wall, `WALL_CATCH_ZONE_M`].
const WALL_MARGIN_M: f64 = 4.0;
/// Within this of the ball he sees where it is without judging its angle, m
/// (as the close read, `close_reads`).
const CLOSE_M: f64 = 4.0;
/// He acts on what he saw this long ago, s (at least 0.1 s: Brenner & Smeets
/// 2018, "Continuously updating one's predictions underlies successful
/// interception").
const SIGHT_DELAY_S: f64 = 0.1;
/// The shortest and longest stretch of the ball's angle he judges a bend
/// over, s (velocity-change detection was measured at presentations of 0.3
/// to 0.9 s: Brouwer, Brenner & Smeets 2002, "Perception of acceleration
/// with short presentation times").
const BEND_WINDOW_S: (f64, f64) = (0.3, 0.6);
/// He sees the bend once the rate of the angle's tangent has changed by this
/// share of itself over the stretch (about 25%: Brouwer et al. 2002; about
/// 20%: Babler & Dannemiller 1993, "Role of image acceleration in judging
/// landing location of free-falling projectiles").
/// This is the mode's setting. No value here is fitted to catches: `weber=5`
/// was tried against MLB's 2024 catches and is reported as an experiment only
/// (docs/calibration/2027-01-02-outfield-fly.md).
pub const BEND_WEBER_PCT: u8 = 25;
/// His glove goes to the ball from this long before it reaches him, s [E].
const REACH_S: f64 = 0.55;
/// He gets down for a ball on the grass from this long before it reaches
/// him, s [E: he sees a roller come for seconds, and bends early].
const GROUND_REACH_S: f64 = 1.0;
/// For a ball that lies still he sets his glove this far short of it, then
/// takes it this far through, m [E].
const SCOOP_M: [f64; 2] = [0.20, 0.12];
/// He judges how the ball's path bends over this long, s [E].
const BEND_SEEN_S: f64 = 0.1;
/// He can no longer correct his glove this long before the ball arrives, s.
/// With [`SIGHT_DELAY_S`] the last sight he uses is 0.19 s old (catchers
/// need about the last 0.19 s: López-Moliner, Brenner, Louw & Smeets 2010).
const HOLD_S: f64 = 0.09;
/// A ball that comes down counts as past his glove when the glove was still
/// closing on it this long before, s [E].
const MISS_WITHIN_S: f64 = 0.25;
/// He takes the ball at this share of his full arm from the shoulder [E].
const TAKE_SHARE: f64 = 0.8;

/// Top speed sideways as a share of forward. Gulin & Vučetić 2023 (a
/// conference abstract: 11 students, 40 m, radar): 19.0 against 30.5 km/h,
/// 0.62, with one sideways technique and no crossover step. An outfielder
/// who has turned his hips runs forward: this share applies only while his
/// hips still face away from his run. The shares between the measured
/// directions are a straight-line estimate [E] (`hip_share`).
const SIDE_SHARE: f64 = 0.62;
/// Top speed backward as a share of forward (Weyand et al. 2010, treadmill:
/// 6.42 against 9.10 m/s, 0.71; Arata: 0.70; Postma et al. 2022: 5.20
/// against 7.63 m/s, 0.68; Gulin & Vučetić 2023: 0.63).
const BACK_SHARE: f64 = 0.70;
/// Peak push backward as a share of forward (Postma et al. 2022: 3.35
/// against 4.58 m/s²).
const BACK_PUSH: f64 = 0.73;
/// Speed lost running with the head turned back to the ball, m/s [E].
/// The size is from Dysterheft et al. 2013: the mean speed of a 9.1 m
/// sprint from a 90° start to the right was 0.28 m/s lower with the head
/// held on a target to the side (0.18 m/s to the left, not significant).
/// That is a short sprint and a target at his side. To charge it for a
/// whole run with the ball behind him is this model's estimate. MLB's own
/// going-back figure is 1 ft/s (0.30 m/s; Petriello 2017).
const HEAD_TURN_MPS: f64 = 0.28;
/// How fast he can swing his lean into a turn, rad/s [E: the trunk rate of
/// the receiving model]. A turn needs its lean: tan(lean) = a/g.
const LEAN_RATE: f64 = 155.0 * DEG;
/// Below this speed he shuffles or walks and always has a shoe down, m/s
/// (running's flight phase begins at about 2 to 2.5 m/s).
const FLIGHT_FROM_MPS: f64 = 2.5;
/// The most cut his legs can owe from time in the air, s of his lateral
/// acceleration [E: one long flight phase].
const OWED_MAX_S: f64 = 0.25;
/// A cut off the outside foot is this much stronger than the stride average,
/// and one off the inside foot this much weaker [E]. The average is the
/// fielder's own lateral acceleration.
const CUT_SPREAD: f64 = 0.25;
/// On his spot he shuffles: within this of his goal and below this speed the
/// ordinary small steps apply, m and m/s [E].
const SETTLE: (f64, f64) = (0.5, 1.0);

#[derive(Clone)]
pub(super) struct Man {
    i: usize,
    body: Skeleton,
    pub(super) gait: Locomotion,
    reach: Reach,
    engaged: bool,
    reaching: bool,
    /// His fitted in-line losses while his own sight replaces them.
    slow: Option<(f64, f64)>,
    /// The tangent of the ball's elevation in his view at each tick of his
    /// present unbroken stretch of sight. A ball lost in the sun empties it.
    sights: VecDeque<(f64, f64)>,
    /// Each tick he saw the ball: when, where it was and how it moved. His
    /// glove and his head go by these and by nothing he did not see.
    seen: VecDeque<(f64, Vec3, Vec3)>,
    /// He saw the ball at his latest tick.
    sees: bool,
    bend: Option<f64>,
    /// How much of a visible bend the angle shows now, signed: 1 at the
    /// threshold, negative when the ball comes down in front of him.
    clear: f64,
    /// His lean into a turn, rad: positive to the right of his path.
    lean: f64,
    /// The cut his legs owe since his last shoe left the ground.
    owed: Vec3,
    last: Option<Gloved>,
    last_t: f64,
    closing: Option<(f64, Vec3, Hit)>,
    placement: Option<(f64, f64)>,
    /// Where he means to take the ball, its velocity as he expects it
    /// there, and when.
    take: Option<(Vec3, Vec3, f64)>,
    /// His glove is going to a ball he expects within his arm's length.
    /// From then his own glove finishes the attempt: a late read that he is
    /// short of it no longer gives the ball to the ordinary reach test.
    can_take: bool,
    /// His glove is on its stroke through a ball that lies on the grass.
    through: bool,
    nearest: Option<(f64, f64, Vec3, Vec3)>,
    track: ManTrack,
}

#[derive(Clone)]
pub(super) struct Outfield {
    cfg: Config,
    origin: Vec3,
    men: Vec<Man>,
}

/// One man over one tick: where his feet took him and where his glove was
/// and is.
#[derive(Clone, Copy)]
struct Moved {
    pos: Vec3,
    vel: Vec3,
    stance: Stance,
    previous: Option<Gloved>,
    gloved: Option<Gloved>,
    /// His own glove decides this ball.
    glove: bool,
}

#[cfg(test)]
thread_local! {
    /// New free balls the ordinary model read while a fielder's fitted
    /// losses were not his own.
    pub(super) static LENT_AT_NEW_BALL: core::cell::Cell<usize> = const { core::cell::Cell::new(0) };
}

#[cfg(test)]
thread_local! {
    /// Test knob: from this time on no glove pose is solved, as when the
    /// solver fails. It shows what a glove that cannot be shown closed does.
    pub(super) static NO_POSE_FROM: core::cell::Cell<f64> = const { core::cell::Cell::new(f64::INFINITY) };
}

/// Test probe, at each new free ball: the ordinary model reassigns the
/// defense from every man's fitted speeds, so they must be his own then
/// (as given, or as the ordinary model sets them once a ball is down).
#[cfg(test)]
pub(super) fn note_new_ball(f: &[Fielder], given: &[FielderAttrs]) {
    let bits = |a: &FielderAttrs| (a.in_slow.to_bits(), a.back_slow.to_bits());
    let own = |(fd, a): (&Fielder, &FielderAttrs)| {
        bits(&fd.a) == bits(a) || bits(&fd.a) == bits(&a.ball_down())
    };
    if !f.iter().zip(given).all(own) {
        LENT_AT_NEW_BALL.with(|n| n.set(n.get() + 1));
    }
}

/// The share of his forward speed he can hold with his hips at this angle to
/// his path (the cosine between them).
fn hip_share(cos: f64) -> f64 {
    let turn = m::acos(cos.clamp(-1.0, 1.0)) / (90.0 * DEG);
    if turn <= 1.0 {
        1.0 - (1.0 - SIDE_SHARE) * turn
    } else {
        SIDE_SHARE + (BACK_SHARE - SIDE_SHARE) * (turn - 1.0)
    }
}

/// The rate and the bend of a series by least squares over its whole span:
/// (first derivative at its middle, second derivative, span).
fn bend_of(samples: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let n = samples.len();
    if n < 5 {
        return None;
    }
    let span = samples[n - 1].0 - samples[0].0;
    let mid = 0.5 * (samples[n - 1].0 + samples[0].0);
    // Normal equations for c0 + c1·s + c2·s² with s centred on the span.
    let (mut s1, mut s2, mut s3, mut s4) = (0.0, 0.0, 0.0, 0.0);
    let (mut y0, mut y1, mut y2) = (0.0, 0.0, 0.0);
    for &(t, y) in samples {
        let s = t - mid;
        s1 += s;
        s2 += s * s;
        s3 += s * s * s;
        s4 += s * s * s * s;
        y0 += y;
        y1 += y * s;
        y2 += y * s * s;
    }
    let n = n as f64;
    let det = n * (s2 * s4 - s3 * s3) - s1 * (s1 * s4 - s3 * s2) + s2 * (s1 * s3 - s2 * s2);
    if det.abs() < 1e-18 {
        return None;
    }
    let c1 = (n * (y1 * s4 - y2 * s3) - y0 * (s1 * s4 - s3 * s2) + s2 * (s1 * y2 - s2 * y1)) / det;
    let c2 = (n * (s2 * y2 - s3 * y1) - s1 * (s1 * y2 - s2 * y1) + y0 * (s1 * s3 - s2 * s2)) / det;
    Some((c1, 2.0 * c2, span))
}

/// The glove the ball reached first has it. Two at the same instant: the
/// first man in the list, so that the same play always gives the same answer.
fn earliest(hits: &[(usize, Hit)]) -> Option<(usize, Hit)> {
    hits.iter()
        .copied()
        .reduce(|first, next| if next.1.t < first.1.t { next } else { first })
}

/// A ball this low is on the grass, m.
const ON_GRASS_Z: f64 = 0.06;
/// He takes a ball on the grass this far in front of his hips, as a share
/// of his height: where his glove shoulder is when he is bent to it (the
/// deep hinge of [`geometry::DEEP_PITCH_DEG`] carries it about that far).
const STAND_OFF: f64 = 0.27;
/// The fastest he can be moving and still get his glove to the grass, m/s
/// [E: a charging fielder scoops a ball on the run at about half his top
/// speed; at a full sprint he cannot bend to it].
const FIELD_MPS: f64 = 4.5;
/// Slower than this a ball does not come to him: he goes to it, m/s [E].
const SLOW_BALL_MPS: f64 = 1.0;
/// A bounce he expects to come up slower than this he expects to roll, m/s [E].
const ROLLS_BELOW_MPS: f64 = 0.6;

/// The lowest his pocket goes over the grass, m, for an opening that faces
/// `face`. The fingers of a glove bend flat on the ground: the soft outer
/// ring of the opening gives, the pocket does not [E].
fn grass_floor(face: Vec3) -> f64 {
    geometry::POCKET * level(face).norm()
}

/// One sight of the ball, and how he carries it on in his head.
struct Sight {
    t: f64,
    ball: (Vec3, Vec3),
    /// How he saw its path bend just before, if he saw that.
    bending: Option<Vec3>,
    /// The spin he believes it has.
    spin: Vec3,
}

impl Sight {
    /// The ball as he expects it now and at each of the next `steps` ticks:
    /// on as its path was bending, off level ground as he believes it
    /// bounces there, then rolling as he believes it slows. The true
    /// ground is not level: the real bounce can differ.
    fn carried_on(
        &self,
        env: &FlightEnv,
        field: &Field,
        now: f64,
        steps: usize,
    ) -> Vec<(Vec3, Vec3)> {
        let radius = env.ball.radius;
        let (mut p, mut v) = self.ball;
        let mut spin = self.spin;
        let mut rolling = p.z <= radius + 0.01 && v.z.abs() < ROLLS_BELOW_MPS;
        let mut pull = self.bending.filter(|_| !rolling).unwrap_or(-Vec3::Z * G);
        let seen_slowing = self
            .bending
            .filter(|_| rolling && level(v).norm() > 1e-6)
            .map(|a| -a.dot(level(v).normalized()));
        let mut step = |h: f64| -> (Vec3, Vec3) {
            if h <= 0.0 {
                return (p, v);
            }
            if rolling {
                let speed = level(v).norm();
                if speed < 1e-9 {
                    (p.z, v) = (radius, Vec3::ZERO);
                    return (p, v);
                }
                let surf = field.surface_at(p.x, p.y);
                let slowing = seen_slowing.unwrap_or(surf.mu_r * G + surf.drag * speed);
                let next = (speed - slowing.max(0.0) * h).max(0.0);
                let way = level(v) * (1.0 / speed);
                p += way * (0.5 * (speed + next) * h);
                (p.z, v) = (radius, way * next);
                return (p, v);
            }
            let (q, w) = (p + v * h + pull * (0.5 * h * h), v + pull * h);
            if q.z >= radius || w.z >= 0.0 {
                (p, v) = (q, w);
                return (p, v);
            }
            // Down inside this step: off level ground, as he believes it.
            let u = ((p.z - radius) / (p.z - q.z)).clamp(0.0, 1.0);
            let mut at = p.lerp(q, u);
            at.z = radius;
            let surf = field.surface_at(at.x, at.y);
            let down = BallState {
                r: at,
                v: v + pull * (h * u),
                w: spin,
            };
            let up = bb_physics::ground::bounce(env, down, &surf, (0.0, 0.0));
            (spin, pull) = (up.w, -Vec3::Z * G);
            if up.v.z < ROLLS_BELOW_MPS {
                rolling = true;
                (p, v) = (at, level(up.v));
            } else {
                let rest = h * (1.0 - u);
                p = at + up.v * rest + pull * (0.5 * rest * rest);
                v = up.v + pull * rest;
            }
            (p, v)
        };
        let before = ((now - self.t) / DT).round().max(0.0) as usize;
        for _ in 0..before {
            step((now - self.t) / before as f64);
        }
        let mut out = Vec::with_capacity(steps + 1);
        out.push(step(0.0));
        for _ in 0..steps {
            out.push(step(DT));
        }
        out
    }
}

/// The ball's whole path swept against one glove over one tick: each
/// flight, each roll and the ball at rest. The first meeting is the one.
fn sweep_path(path: &BallPath, a: &Gloved, b: &Gloved, origin: Vec3, radius: f64) -> Option<Hit> {
    use bb_physics::ground::Segment;
    let on_ground = |from: f64, to: f64| {
        let (from, to) = (from.max(a.t), to.min(b.t));
        if to <= from {
            return None;
        }
        let knot = |t: f64| {
            let (r, v) = path.at(t);
            bb_physics::Knot {
                t,
                s: BallState {
                    r,
                    v,
                    w: Vec3::ZERO,
                },
            }
        };
        let rolled = bb_physics::Trajectory {
            knots: vec![knot(from), knot(0.5 * (from + to)), knot(to)],
            ..Default::default()
        };
        contact::sweep_gloved(a, b, &rolled, origin, radius, false)
    };
    for (k, segment) in path.segments.iter().enumerate() {
        let hit = match segment {
            Segment::Flight { tr, .. } => contact::sweep_gloved(a, b, tr, origin, radius, false),
            Segment::Roll { t0, .. } => {
                let until = match path.segments.get(k + 1) {
                    Some(Segment::Flight { tr, .. }) => tr.first().t,
                    Some(Segment::Roll { t0, .. }) => *t0,
                    None => f64::INFINITY,
                };
                on_ground(*t0, until)
            }
        };
        if hit.is_some() {
            return hit;
        }
    }
    // After its last flight it lies where it stopped.
    match path.segments.last() {
        Some(Segment::Flight { tr, .. }) => on_ground(tr.last().t, f64::INFINITY),
        _ => None,
    }
}

fn level(v: Vec3) -> Vec3 {
    Vec3::new(v.x, v.y, 0.0)
}

fn bounded(v: Vec3, max: f64) -> Vec3 {
    let n = v.norm();
    if n > max { v * (max / n) } else { v }
}

impl Man {
    /// He stands at his spot, facing home plate.
    pub(super) fn new(i: usize, fd: &Fielder, origin: Vec3) -> Option<Self> {
        let body = Skeleton::new(fd.a.height, 1.0, fd.a.throws)?.with_deep_bend();
        let mut gait = Locomotion::new(body, fd.pos - origin, -fd.pos);
        gait.set_scoop(FIELD_MPS);
        Some(Self {
            i,
            body,
            gait,
            reach: Reach::default(),
            engaged: false,
            reaching: false,
            slow: None,
            sights: VecDeque::new(),
            seen: VecDeque::new(),
            sees: true,
            bend: None,
            clear: 0.0,
            lean: 0.0,
            owed: Vec3::ZERO,
            last: None,
            last_t: f64::NEG_INFINITY,
            closing: None,
            placement: None,
            take: None,
            can_take: false,
            through: false,
            nearest: None,
            track: ManTrack {
                id: fd.id,
                height: fd.a.height,
                throws: fd.a.throws,
                evidence: Evidence::default(),
                ticks: 0,
                missing_poses: 0,
                frames: Vec::new(),
            },
        })
    }

    /// The share of a run along his line of sight that what he has seen of
    /// the ball's angle supports (`toward` positive: at the ball). It holds
    /// his first commitment only. Once he has seen the bend from where he
    /// stood, his own run changes the angle and his ordinary read steers him.
    fn sees_way(&self, toward: f64, soft: bool) -> f64 {
        if self.bend.is_some() {
            1.0
        } else if soft && self.clear * toward < 0.0 {
            self.clear.abs().min(1.0)
        } else {
            0.0
        }
    }

    /// Judge the newest stretch of the angle he has had time to take in.
    /// `sights` is one unbroken stretch of sight, so a ball the sun hid
    /// starts the judgment again.
    fn judge(&mut self, t: f64, weber: f64) {
        let upto = t - SIGHT_DELAY_S;
        let from = upto - BEND_WINDOW_S.1;
        let window: Vec<(f64, f64)> = self
            .sights
            .iter()
            .copied()
            .filter(|s| s.0 >= from - 1e-9 && s.0 <= upto + 1e-9)
            .collect();
        let (Some(first), Some(last)) = (window.first(), window.last()) else {
            return;
        };
        if last.0 - first.0 < BEND_WINDOW_S.0 - 1e-9 {
            return;
        }
        let Some((rise, bend, span)) = bend_of(&window) else {
            return;
        };
        let change = bend * span;
        if change.abs() <= 1e-4 {
            self.clear = 0.0;
            return;
        }
        self.clear = change / (weber * rise.abs()).max(1e-9);
        if self.clear.abs() >= 1.0 && self.bend.is_none() {
            self.bend = Some(bend.signum());
            self.track.evidence.bend_seen = Some((t, bend.signum()));
        }
    }

    /// His fitted losses go back to the ordinary model.
    fn give_back(&mut self, fd: &mut Fielder) {
        if let Some((in_slow, back_slow)) = self.slow.take() {
            (fd.a.in_slow, fd.a.back_slow) = (in_slow, back_slow);
        }
    }

    /// The next velocity his body allows toward the one he wants.
    pub(super) fn limited(&mut self, fd: &Fielder, mut want: Vec3, to_ball: Vec3, dt: f64) -> Vec3 {
        let stance = self.gait.stance();
        let forward = stance.forward;
        let speed = want.norm();
        if speed > 1e-9 {
            let dir = want * (1.0 / speed);
            // His hips limit the speed, and so does a head turned back.
            let away = (-dir.dot(to_ball) / 0.5).clamp(0.0, 1.0);
            let cap = fd.a.speed * hip_share(dir.dot(forward)) - HEAD_TURN_MPS * away;
            if speed > cap {
                want = dir * cap;
            }
        }
        let ask = want - fd.vel;
        let pace = fd.vel.norm();
        if pace < FLIGHT_FROM_MPS {
            // A shuffle or a walk always has a shoe down, and no lean to swing.
            (self.lean, self.owed) = (0.0, Vec3::ZERO);
            let back = (-ask.normalized().dot(forward)).max(0.0);
            return fd.vel + ask * (1.0 - (1.0 - BACK_PUSH) * back);
        }
        // Along his path his fitted speed law is already a stride's average.
        // Across it is a cut: it needs its lean and a shoe on the ground.
        let heading = fd.vel * (1.0 / pace);
        let along = heading * ask.dot(heading);
        let across = ask - along;
        let right = heading.cross(Vec3::Z);
        let side = across.dot(right);
        let goal = m::atan2(side / dt, G);
        self.lean += (goal - self.lean).clamp(-LEAN_RATE * dt, LEAN_RATE * dt);
        // What his lean lets him turn this tick, never more than he asks.
        let can = if self.lean * side > 0.0 {
            (G * m::tan(self.lean.abs()) * dt).min(side.abs())
        } else {
            0.0
        };
        let turn = right * (can * side.signum());
        let planted = stance.left.planted || stance.right.planted;
        if !planted {
            // In the air, nothing to turn against: his legs owe the cut.
            self.owed = bounded(self.owed + turn, fd.a.a_lat * OWED_MAX_S);
            return fd.vel + along;
        }
        // A shoe on the ground pays back what his legs owe, at up to as much
        // again as the turn itself (he is on the ground half of a stride).
        let pay = bounded(self.owed, fd.a.a_lat * dt);
        self.owed -= pay;
        let mut cut = pay + turn;
        // The foot outside the turn drives it. The inside foot is weaker.
        let hips = forward.cross(Vec3::Z);
        let outside = if cut.dot(hips) > 0.0 {
            stance.left.load
        } else {
            stance.right.load
        };
        cut *= 1.0 + CUT_SPREAD * (2.0 * outside - 1.0);
        fd.vel + along + cut
    }
}

impl Outfield {
    pub(super) fn start(sim: &Sim<'_>, cfg: Option<Config>) -> Option<Box<Self>> {
        let cfg = cfg?;
        let origin = base_pos(1);
        let men = (6..9)
            .filter_map(|i| Man::new(i, &sim.f[i], origin))
            .collect();
        Some(Box::new(Self { cfg, origin, men }))
    }

    fn man(&self, i: usize) -> Option<&Man> {
        self.men.iter().find(|m| m.i == i)
    }

    /// Every man's fitted losses go back to the ordinary model.
    fn give_back(&mut self, f: &mut [Fielder]) {
        for man in &mut self.men {
            man.give_back(&mut f[man.i]);
        }
    }

    /// The engaged outfielder's next position and velocity, in place of the
    /// ordinary step. `ball` is where the ball is now: he sees which way it
    /// lies while the sun does not hide it, never where it will come down.
    pub(super) fn step(
        &mut self,
        i: usize,
        fd: &mut Fielder,
        t: f64,
        t_contact: f64,
        (ball, ball_v): (Vec3, Vec3),
    ) -> Option<(Vec3, Vec3)> {
        let cfg = self.cfg;
        let man = self.men.iter_mut().find(|m| m.i == i && m.engaged)?;
        if fd.dove || t < t_contact + fd.a.reaction || man.closing.is_some() {
            return None;
        }
        if !cfg.pacing {
            fd.be_there_by = None;
        }
        let legacy = gather_step(fd, fielder_step(fd, t, t_contact));
        let mut want = legacy.1;
        // He turns his head to where he sees the ball: with the sun in his
        // eyes, to where he last saw it.
        let ball = if man.sees {
            ball
        } else {
            man.seen.back().map_or(ball, |s| s.1)
        };
        let sight = level(ball - fd.pos);
        let far = sight.norm();
        let to_ball = if far > 1e-9 {
            sight * (1.0 / far)
        } else {
            Vec3::ZERO
        };
        let mut held = false;
        if cfg.optical && far > CLOSE_M {
            // Along his line of sight he goes only the way the angle has
            // shown him. Across it he sees the ball move at once.
            let along = want.dot(to_ball);
            let share = man.sees_way(along, cfg.soft);
            if along.abs() > 1e-9 && share < 1.0 {
                want -= to_ball * (along * (1.0 - share));
                held = true;
            }
        }
        if cfg.glove && ball.z <= ON_GRASS_Z && ball_v.z.abs() < ROLLS_BELOW_MPS && far > 1e-9 {
            // A ball on the grass he takes in front of his feet, under his
            // bent glove shoulder. He cannot bend to it at a run: he comes
            // to it no faster than he can be down to a walk there.
            let room = far - STAND_OFF * fd.a.height;
            let away = ball_v.dot(to_ball).max(0.0);
            // A ball that runs away faster than that he follows and gains
            // on slowly, until it slows.
            let most = m::sqrt(FIELD_MPS * FIELD_MPS + 2.0 * BRAKE * room.max(0.0)).max(away + 1.0);
            let closing = want.dot(to_ball);
            if room < 0.0 {
                want += to_ball * (-closing + (room / DT).max(-2.0) + away);
            } else if closing > most {
                want -= to_ball * (closing - most);
            }
        }
        if !cfg.body {
            if !held {
                return Some(legacy);
            }
            // Held on his line of sight: the ordinary speed law toward what is left.
            let vel = fd.vel + bounded(want - fd.vel, fd.a.speed / fd.a.tau_a * DT);
            return Some((fd.pos + vel * DT, vel));
        }
        let near = level(fd.target - fd.pos).norm() <= SETTLE.0;
        if near && fd.vel.norm() <= SETTLE.1 && want.norm() <= SETTLE.1 {
            // On his spot he shuffles with the ordinary small steps.
            (man.lean, man.owed) = (0.0, Vec3::ZERO);
            return Some(if held {
                (fd.pos + want * DT, want)
            } else {
                legacy
            });
        }
        let vel = man.limited(fd, want, to_ball, DT);
        Some((fd.pos + vel * DT, vel))
    }
}

impl Sim<'_> {
    /// His own glove decides this ball: the ordinary capture test leaves him out.
    pub(super) fn outfield_glove(&self, i: usize) -> bool {
        self.outfield
            .as_ref()
            .is_some_and(|of| of.man(i).is_some_and(|m| self.own_glove(m, of.cfg)))
    }

    /// At every new free ball each outfielder's fitted speeds are his own
    /// again, before the ordinary model reads the ball and reassigns the defense.
    pub(super) fn outfield_give_back(&mut self) {
        if let Some(of) = self.outfield.as_mut() {
            of.give_back(&mut self.f);
        }
    }

    /// A batted or loose ball that nobody holds: in the air, on a hop,
    /// rolling or at rest. A throw that has come down is not one.
    fn loose_ball(&self) -> bool {
        matches!(self.ball, Ball::Free { .. }) && self.hop.is_none()
    }

    /// His glove is his own for every batted or loose ball, in the air and
    /// on the ground. The ordinary reach test never takes one for him.
    fn own_glove(&self, _man: &Man, cfg: Config) -> bool {
        cfg.glove && self.loose_ball()
    }

    /// The ball is in a closing glove: it touches nothing else.
    pub(super) fn outfield_closing(&self) -> bool {
        self.outfield
            .as_ref()
            .is_some_and(|of| of.men.iter().any(|m| m.closing.is_some()))
    }

    /// A ball in a closing glove moves with the pocket. Every observer and
    /// the recorder see it there: nobody sees the path it would have flown.
    pub(super) fn outfield_carried(&self) -> Option<(Vec3, Vec3)> {
        let of = self.outfield.as_ref()?;
        let man = of.men.iter().find(|m| m.closing.is_some())?;
        let (until, offset, _) = man.closing?;
        let last = man.last?;
        let left = ((until - last.t) / contact::CLOSE_S).clamp(0.0, 1.0);
        Some((
            of.origin + last.pose.pocket + offset * left,
            self.f[man.i].vel,
        ))
    }

    fn outfield_forward(&self, man: &Man) -> Vec3 {
        man.gait.stance().forward
    }

    fn open_fly(&self) -> bool {
        self.ball_gen == 0
            && self.out.first_handling.is_none()
            && matches!(self.ball, Ball::Free { .. })
            && self.ball_still_up()
    }

    /// Each outfielder who chases a batted or loose ball runs it with his
    /// own body: in the air, at the wall, on a hop and on the ground.
    pub(super) fn outfield_engage(&mut self) {
        let Some(mut of) = self.outfield.take() else {
            return;
        };
        let open = self.open_fly();
        let loose = self.loose_ball();
        let t = self.t;
        for man in &mut of.men {
            let fd = &self.f[man.i];
            if man.closing.is_some() {
                continue;
            }
            let engage = loose
                && fd.role == Role::Chase
                && fd.peel.is_none()
                && fd.belief.is_some()
                && t >= self.inp.t_contact + fd.a.reaction;
            let fd = &mut self.f[man.i];
            // The fitted loss on his line of sight is off while his own body
            // runs down a fly: at once, or from when he sees the bend.
            let free =
                engage && open && !of.cfg.line_loss && (!of.cfg.caution || man.bend.is_some());
            if free && man.slow.is_none() {
                man.slow = Some((fd.a.in_slow, fd.a.back_slow));
                (fd.a.in_slow, fd.a.back_slow) = (0.0, 0.0);
            }
            if !free {
                man.give_back(fd);
            }
            if engage {
                let e = &mut man.track.evidence;
                e.engaged = Some((e.engaged.map_or(t, |x| x.0), t));
            }
            man.engaged = engage;
            man.can_take &= engage;
        }
        self.outfield = Some(of);
    }

    /// Where he sends his glove. He acts on the newest sight of the ball he
    /// has had [`SIGHT_DELAY_S`] to take in, and carries it on as its path
    /// was bending then. If the sun has hidden the ball for longer than the
    /// eye-to-hand delay he has no such sight: his glove goes by where he
    /// believes the ball is (his track, run on with his own physics). His own hands add the same
    /// keyed error as the ordinary glove test. Nothing here reads a ball he
    /// did not see, or the ball's flight after his sight of it.
    fn outfield_aim(&self, man: &mut Man, origin: Vec3) -> Option<(Aim, f64)> {
        let fd = &self.f[man.i];
        let due = self.t - SIGHT_DELAY_S;
        // A ball on the grass he gets down for early.
        let on_grass = man.seen.back().is_some_and(|s| {
            s.1.z <= ON_GRASS_Z && s.2.z.abs() < ROLLS_BELOW_MPS
        });
        let reach_s = if on_grass { GROUND_REACH_S } else { REACH_S };
        let steps = (reach_s / DT).ceil() as usize + 1;
        // A sight lost for no longer than the game's eye-to-hand delay still
        // guides his glove (`sun_glare::HAND_DELAY_S`, as in the ordinary model).
        let newest = man.seen.iter().rposition(|s| s.0 <= due + 1e-9);
        let fresh = newest.filter(|&k| due - man.seen[k].0 <= sun_glare::HAND_DELAY_S + 1e-9);
        // The ball as he expects it `k` ticks from now: (place, velocity).
        let expected: Vec<(Vec3, Vec3)> = if let Some(k) = fresh {
            let (seen_t, b, v) = man.seen[k];
            // He saw how the ball's path was bending over the last
            // [`BEND_SEEN_S`] before that sight of it.
            let bending = man
                .seen
                .iter()
                .take(k)
                .rev()
                .find(|s| s.0 <= seen_t - BEND_SEEN_S + 1e-9)
                .filter(|s| s.0 >= seen_t - 2.0 * BEND_SEEN_S - 1e-9)
                .map(|s| (v - s.2) * (1.0 / (seen_t - s.0)));
            let spin = self.track_now(man.i).map_or(Vec3::ZERO, |tr| tr.w);
            let sight = Sight {
                t: seen_t,
                ball: (b, v),
                bending,
                spin,
            };
            sight.carried_on(self.inp.env, self.inp.field, self.t, steps)
        } else {
            let mut tr = self.track_now(man.i)?;
            (0..=steps)
                .map(|n| {
                    tr = tr.run_to(self.inp.env, self.t + n as f64 * DT, self.inp.t_contact);
                    (tr.r(), tr.v())
                })
                .collect()
        };
        let h = fd.a.height;
        // He takes it as soon as it comes within a bent arm of his glove
        // shoulder, out in front of him. If it never does, where it passes
        // nearest. His body carries on as it moves now.
        let easy = TAKE_SHARE * man.body.pocket_reach();
        let forward = self.outfield_forward(man);
        // His glove shoulder comes down for a low ball: all the way when he
        // is slow enough to bend his knees, less at a run [E: the hinge and
        // the crouch of `Reach` and `Locomotion`].
        let bent = Locomotion::bend_share(Some(FIELD_MPS), fd.vel.norm());
        let lowest = (0.55 - 0.24 * bent) * h;
        let shoulder_at = |ball: Vec3| {
            let z = (ball.z + 0.25 * h).clamp(lowest, 0.80 * h);
            // Bent over, his shoulder is out in front of his hips.
            let bent = ((0.80 * h - z) / (0.49 * h)).clamp(0.0, 1.0);
            Vec3::Z * z
                + forward * (STAND_OFF * h * bent)
                + forward.cross(Vec3::Z) * (man.body.lateral().y * geometry::SHOULDER_HALF * h)
        };
        // How far his feet carry him in the next `ahead` s: he knows where
        // he means to go and how he means to get there (his own next steps,
        // as he plans them now).
        let mut me = fd.clone();
        let mut carried = Vec::with_capacity(steps + 2);
        for k in 0..=steps + 1 {
            carried.push(me.pos - fd.pos);
            let (pos, vel) = fielder_step(&me, self.t + k as f64 * DT, self.inp.t_contact);
            (me.prior_vel, me.pos, me.vel) = (me.vel, pos, vel);
        }
        let carry = |ahead: f64| {
            let at = (ahead / DT).clamp(0.0, steps as f64);
            let k = at.floor() as usize;
            carried[k].lerp(carried[k + 1], at - k as f64)
        };
        // In the last [`HOLD_S`] he has no newer sight of the ball to use:
        // the point and the instant he judged stay. He still feels his own
        // feet, so his arm keeps the glove going to that point.
        let held = man
            .take
            .filter(|take| take.2 - self.t <= HOLD_S && self.t <= take.2 + 2.0 * DT);
        let (point, vel, ahead) = if let Some((point, vel, at)) = held {
            (point, vel, (at - self.t).max(0.0))
        } else {
            let mut best: Option<(f64, f64, Vec3, Vec3)> = None;
            for (k, &(ball, vel)) in expected.iter().enumerate() {
                let ahead = k as f64 * DT;
                let shoulder = fd.pos + carry(ahead) + shoulder_at(ball);
                let d = (ball - shoulder).norm();
                if d <= easy {
                    // Where it crosses that arm's length, between two samples.
                    best = Some(match best {
                        Some((before, far, at, _)) if far > easy => {
                            let u = (far - easy) / (far - d);
                            (before + (ahead - before) * u, easy, at.lerp(ball, u), vel)
                        }
                        _ => (ahead, d, ball, vel),
                    });
                    break;
                }
                if best.is_none_or(|x| d < x.1) {
                    best = Some((ahead, d, ball, vel));
                }
            }
            let Some((ahead, d, point, vel)) = best else {
                (man.take, man.can_take) = (None, false);
                return None;
            };
            if ahead >= reach_s || d > 2.0 * man.body.pocket_reach() {
                (man.take, man.can_take) = (None, false);
                return None;
            }
            man.take = Some((point, vel, self.t + ahead));
            man.can_take = d <= man.body.pocket_reach();
            (point, vel, ahead)
        };
        // Set in his body now, so that his feet carry the glove to the point.
        let rel = point - carry(ahead) - fd.pos;
        // The opening faces the way the ball comes. A slow or still ball he
        // goes down to: the opening faces it along the grass, fingers down.
        // On the grass what counts is how the ball moves to him as he runs:
        // a ball he runs down from behind comes into a glove that faces
        // forward.
        let low = point.z <= ON_GRASS_Z;
        let mine = if ahead >= DT {
            (carry(ahead) - carry(ahead - DT)) * (1.0 / DT)
        } else {
            level(fd.vel)
        };
        let coming = if low { level(vel - mine) } else { vel };
        let face = if coming.norm() >= SLOW_BALL_MPS {
            -coming.normalized()
        } else {
            let to = level(rel - shoulder_at(point));
            if to.norm_sq() > 1e-6 { to.normalized() } else { forward }
        };
        // A ball that lies still does not come into his glove: he sets the
        // glove short of it and takes it through the ball, along the grass.
        let mut rel = rel;
        let still = low && coming.norm() < SLOW_BALL_MPS;
        if still {
            let along = if level(face).norm_sq() > 1e-6 {
                level(face).normalized()
            } else {
                forward
            };
            let spot = |far: f64| {
                let mut at = rel + along * far;
                at.z = grass_floor(face);
                at
            };
            let glove = man.last.map(|g| g.pose.pocket + origin - fd.pos);
            let (set, past) = (spot(-SCOOP_M[0]), spot(SCOOP_M[1]));
            if let Some(glove) = glove {
                if !man.through && (glove - set).norm() < 0.05 {
                    man.through = true;
                } else if man.through && (glove - past).norm() < 0.03 {
                    man.through = false;
                }
            }
            rel = if man.through { past } else { set };
        } else {
            man.through = false;
        }
        let (ex, ez) = *man
            .placement
            .get_or_insert_with(|| glove_placement(self.inp.seed, self.inp.play, fd));
        // With no sight to act on he is on his belief already: the ordinary
        // model's pull toward it is not added a second time.
        let (view, off) = self.glove_sight(man.i);
        let off = if fresh.is_some() { off } else { [0.0; 2] };
        let out = as_at_shoulder(m::hypot(rel.x, rel.y), rel.z.max(0.0));
        let sigma =
            fd.a.hands * bag_throw::mitt(fd.id) * glove_sigma_mult(view, out, Take::Standing);
        let side = face.cross(Vec3::Z);
        let side = if side.norm_sq() > 1e-12 {
            side.normalized()
        } else {
            Vec3::X
        };
        let up = side.cross(face);
        let error = side * (sigma * ex + off[0]) + up * (sigma * ez + off[1]);
        let mut target = fd.pos + rel + error - origin;
        target.z = target.z.max(grass_floor(face));
        Some((Aim { target, face }, ahead))
    }

    /// One man's body over the elapsed tick: what he saw, where he sends
    /// his glove and where it is now. Nothing here changes the ball.
    fn outfield_body(
        &self,
        man: &mut Man,
        cfg: Config,
        origin: Vec3,
        open: bool,
        (ball, ball_v): (Vec3, Vec3),
    ) -> Option<Moved> {
        let t = self.t;
        if t <= man.last_t {
            return None;
        }
        let dt = if man.last_t.is_finite() {
            t - man.last_t
        } else {
            0.0
        };
        man.last_t = t;
        let i = man.i;
        let (pos, vel) = (self.f[i].pos, self.f[i].vel);
        let watching = matches!(self.ball, Ball::Free { .. });
        // The sun can hide the ball from him (the game's own glare test).
        // A tick he does not see it adds nothing to what he knows.
        let eye = pos + Vec3::Z * EYE_H;
        man.sees = !self
            .inp
            .sun
            .is_some_and(|sun| sun_glare::hides(sun, eye, ball, self.inp.env.ball.radius));
        let loose = self.loose_ball();
        if !loose {
            man.seen.clear();
        }
        if loose && t >= self.inp.t_contact + self.f[i].a.reaction {
            if man.sees {
                man.seen.push_back((t, ball, ball_v));
            }
            if man.sees && open {
                let far = m::hypot(ball.x - eye.x, ball.y - eye.y).max(0.5);
                man.sights.push_back((t, (ball.z - eye.z) / far));
                while man.sights.front().is_some_and(|s| s.0 < t - 1.0) {
                    man.sights.pop_front();
                }
                man.judge(t, f64::from(cfg.weber_pct) / 100.0);
            } else {
                // The stretch he judges a bend over is broken.
                man.sights.clear();
                man.clear = 0.0;
            }
            while man.seen.front().is_some_and(|s| s.0 < t - 1.0) {
                man.seen.pop_front();
            }
        }
        let glove = self.own_glove(man, cfg);
        let fd = &self.f[i];
        // A man called off leaves the ball to the caller, and a man who has
        // just had it off his glove needs a moment before he can go again.
        let goes = !(fd.peel.is_some() && fd.role == Role::Backup)
            && t >= fd.blocked_until
            && t >= self.inp.t_contact + fd.a.reaction;
        let aim = if man.closing.is_some() {
            man.last.map(|g| Aim {
                target: g.pose.pocket + vel * dt,
                face: g.glove_normal,
            })
        } else if glove && goes {
            self.outfield_aim(man, origin).map(|a| a.0)
        } else {
            None
        };
        // He turns to watch the ball: with the sun in his eyes, to where he
        // last saw it. With his glove going up he squares to the way the
        // ball comes and no longer turns under it.
        let look = if man.sees {
            ball
        } else {
            man.seen.back().map_or(ball, |s| s.1)
        };
        let facing = if let Some(a) = aim.filter(|a| level(a.face).norm_sq() > 1e-4) {
            level(a.face)
        } else if watching && (look - pos).reject(Vec3::Z).norm_sq() > 1e-6 {
            (look - pos).reject(Vec3::Z)
        } else {
            man.gait.stance().forward
        };
        man.gait.set_reach_target(aim.map(|a| a.target));
        let stance = man.gait.advance(dt, pos - origin, vel, facing);
        let was_reaching = man.reaching;
        man.reaching = aim.is_some();
        if man.reaching && !was_reaching {
            man.reach = Reach::default();
            man.track.evidence.reach_from.get_or_insert(t);
        }
        let gloved = if man.reaching {
            man.reach
                .advance(&man.body, stance, aim, dt)
                .map(|(mut pose, glove_normal)| {
                    // The grass stops his glove.
                    let under = grass_floor(glove_normal) - pose.pocket.z;
                    if under > 0.0 {
                        let lifted = pose.pocket + Vec3::Z * under;
                        man.body.yield_glove(&mut pose, lifted);
                    }
                    (pose, glove_normal)
                })
                .map(|(pose, glove_normal)| Gloved {
                    t,
                    pose,
                    stance,
                    glove_normal,
                })
        } else {
            None
        };
        #[cfg(test)]
        let gloved = gloved.filter(|_| t < NO_POSE_FROM.with(core::cell::Cell::get));
        man.track.ticks += 1;
        man.track.missing_poses += usize::from(man.reaching && gloved.is_none());
        Some(Moved {
            pos,
            vel,
            stance,
            previous: if was_reaching { man.last } else { None },
            gloved,
            glove,
        })
    }

    /// The ball in a closing glove: control once the glove has closed, and
    /// no control without a pose to show it closed. The ball as the
    /// recording shows it this tick, relative to the origin.
    fn outfield_close(&mut self, of: &mut Outfield, k: usize, moved: Moved) -> Option<Vec3> {
        let (t, origin) = (self.t, of.origin);
        let (until, offset, hit) = of.men[k].closing?;
        let i = of.men[k].i;
        match (moved.previous, moved.gloved) {
            (Some(a), Some(b)) if until <= t => {
                // The glove has closed: control, at the pocket.
                let u = ((until - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
                let point = origin + a.pose.pocket.lerp(b.pose.pocket, u);
                // The rules take facts in order of time. A fact already given
                // for this tick's end keeps its place before this one.
                let at = until.max(self.last_fact_t);
                let stretched = level(point - moved.pos).norm() > REACH;
                if self.inp.record && until > a.t && until < b.t {
                    self.out.ball_track.push((until, point));
                }
                of.men[k].closing = None;
                of.men[k].track.evidence.control = Some(until);
                of.give_back(&mut self.f);
                self.take_control(i, at, (point, hit.incoming), false, stretched, false);
                Some(b.pose.pocket)
            }
            (_, Some(b)) => {
                let left = ((until - t) / contact::CLOSE_S).clamp(0.0, 1.0);
                Some(b.pose.pocket + offset * left)
            }
            (a, None) => {
                // With no pose there is no evidence of closure. The ball
                // comes out where the glove last was, still in the air.
                of.men[k].closing = None;
                let from = a.map_or(moved.pos + Vec3::Z * (0.6 * self.f[i].a.height), |g| {
                    origin + g.pose.pocket
                });
                of.give_back(&mut self.f);
                self.note_muff_at(i, (from, hit.incoming), 1.0, false, true, (t, true));
                self.f[i].blocked_until = t + 0.5;
                self.set_free_at(
                    BallState {
                        r: from,
                        v: moved.vel,
                        w: Vec3::ZERO,
                    },
                    t,
                );
                None
            }
        }
    }

    /// The ball met man `k`'s glove at `h`: a fact for the rules at its own
    /// time, then a closing pocket or a live ball off the rim.
    fn outfield_contact(&mut self, of: &mut Outfield, k: usize, moved: Moved, h: Hit) {
        let radius = self.inp.env.ball.radius;
        let i = of.men[k].i;
        let (Some(a), Some(b)) = (moved.previous, moved.gloved) else {
            return;
        };
        of.men[k].track.evidence.hit = Some(h);
        let in_flight = self.no_catch_at.is_none()
            && match &self.ball {
                Ball::Free { path, .. } => path.bounces.first().is_none_or(|x| x.0 > h.t),
                _ => false,
            };
        // The rules take facts in order of time. A fact already given for
        // this tick's end keeps its place before this one.
        let at = h.t.max(self.last_fact_t);
        if self.inp.record && h.t > a.t && h.t < b.t {
            self.out.ball_track.push((h.t, h.point));
        }
        self.f[i].attempts += 1;
        if self.out.first_handling.is_none() {
            self.out.first_handling = Some((at, self.f[i].id));
        }
        if self.caught_at.is_none() {
            self.emit(Input::BallTouched {
                t: at,
                what: Touch::Fielder {
                    x: h.point.x,
                    y: h.point.y,
                    on_ground: h.point.z <= radius + ON_GROUND_TOL_M,
                },
            });
        }
        // The first flight is over. From here the ordinary model reads
        // every man with his own fitted speeds.
        of.give_back(&mut self.f);
        if h.kind == Kind::Pocket {
            let u = ((h.t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
            let offset = h.point - of.origin - a.pose.pocket.lerp(b.pose.pocket, u);
            of.men[k].closing = Some((h.t + contact::CLOSE_S, offset, h));
        } else {
            // Off the rim: the ball stays live, from where and when it struck.
            let frac = level(h.point - moved.pos).norm() / REACH;
            self.note_muff_at(
                i,
                (h.point, h.incoming),
                frac,
                frac > 1.0,
                h.kind == Kind::Rim,
                (h.t, in_flight),
            );
            self.f[i].blocked_until = h.t + 0.5;
            self.hop = None;
            // A ball at rest stays put when he fumbles the pickup, its path
            // unchanged; the runners still see the fumble. A moving ball
            // leaves from the contact point.
            let still = h.incoming.norm() < 1e-9
                && h.point.z <= self.inp.env.ball.radius + 1e-6;
            if still || !h.velocity.norm().is_finite() {
                self.schedule_loose_look();
            } else {
                self.set_free_at(
                    BallState {
                        r: h.point,
                        v: h.velocity,
                        w: h.spin,
                    },
                    h.t,
                );
            }
        }
    }

    /// Once per tick after the fielders' footpaths advance and before the
    /// runners' base touches are sampled: each outfielder's body follows
    /// his path, and every raised glove is swept through the ball's flight
    /// over the elapsed tick. The earliest glove the ball reaches has it.
    pub(super) fn advance_outfield(&mut self) {
        let Some(mut of) = self.outfield.take() else {
            return;
        };
        let (t, origin, cfg) = (self.t, of.origin, of.cfg);
        let radius = self.inp.env.ball.radius;
        let open = self.open_fly();
        let flying = self.ball_at(t);
        let moved: Vec<Option<Moved>> = of
            .men
            .iter_mut()
            .map(|man| self.outfield_body(man, cfg, origin, open, flying))
            .collect();
        // Where the recording shows the ball this tick, and in whose pocket.
        let mut shown = flying.0 - origin;
        let mut holder = None;
        if let Some(k) = of.men.iter().position(|m| m.closing.is_some()) {
            if let Some(mv) = moved[k] {
                match self.outfield_close(&mut of, k, mv) {
                    Some(pocket) => (shown, holder) = (pocket, Some(k)),
                    None => shown = self.ball_at(t).0 - origin,
                }
            }
        } else if self.loose_ball() {
            let mut hits = Vec::new();
            for (k, man) in of.men.iter_mut().enumerate() {
                let Some(mv) = moved[k].filter(|mv| mv.glove) else {
                    continue;
                };
                let (Some(a), Some(b)) = (mv.previous, mv.gloved) else {
                    continue;
                };
                // How near the ball came to the middle of his glove.
                let gap = (flying.0 - origin - b.pose.pocket).norm();
                if open && man.nearest.is_none_or(|n| gap < n.1) {
                    man.nearest = Some((t, gap, flying.0, flying.1));
                }
                let hit = match &self.ball {
                    Ball::Free { path, .. } => sweep_path(path, &a, &b, origin, radius),
                    _ => None,
                };
                hits.extend(hit.map(|h| (k, h)));
            }
            if let Some((k, h)) = earliest(&hits)
                && let Some(mv) = moved[k]
            {
                self.outfield_contact(&mut of, k, mv, h);
                if let (Some((until, offset, _)), Some(b)) = (of.men[k].closing, mv.gloved) {
                    let left = ((until - t) / contact::CLOSE_S).clamp(0.0, 1.0);
                    (shown, holder) = (b.pose.pocket + offset * left, Some(k));
                } else {
                    // Off the rim it is on its new path already.
                    shown = self.ball_at(t).0 - origin;
                }
            }
        }
        let down =
            matches!(self.ball, Ball::Free { .. }) && !self.ball_still_up() && self.ball_gen == 0;
        for (k, man) in of.men.iter_mut().enumerate() {
            let Some(mv) = moved[k] else { continue };
            let i = man.i;
            if down
                && man.closing.is_none()
                && man.track.evidence.hit.is_none()
                && man.track.evidence.missed.is_none()
                && let Some((at, gap, p, v)) = man.nearest.take()
                && at >= t - MISS_WITHIN_S
            {
                // It came down past a glove he had up for it to the end. The
                // scorer hears of it as it was when it went by: in the air.
                man.track.evidence.missed = Some((at, gap));
                if gap <= man.body.pocket_reach() {
                    let frac = level(p - mv.pos).norm() / REACH;
                    self.note_muff_at(i, (p, v), frac, false, false, (at, true));
                    self.f[i].attempts += 1;
                }
            }
            if self.inp.record {
                let pose = mv
                    .gloved
                    .map(|g| g.pose)
                    .or_else(|| (!man.reaching).then(|| man.gait.runner_pose()));
                man.track.frames.push(Frame {
                    t,
                    root: mv.pos - origin,
                    velocity: mv.vel,
                    stance: mv.stance,
                    pose,
                    glove_normal: mv.gloved.map(|g| g.glove_normal),
                    ball: shown,
                    in_pocket: holder == Some(k),
                    engaged: man.engaged,
                    sees: man.sees,
                });
            }
            man.last = mv.gloved;
        }
        self.outfield = Some(of);
    }

    /// Hand the measured record to the play's output.
    pub(super) fn finish_outfield(&mut self) {
        // A first touch the ordinary model gave a man whose own body ran the
        // chase is always recorded as handed back.
        if let (Some(of), Some((t, id))) = (self.outfield.as_mut(), self.out.first_handling) {
            for man in of.men.iter_mut().filter(|m| m.track.id == id) {
                let e = &mut man.track.evidence;
                if e.engaged.is_some() && e.hit.is_none() && e.handed_back.is_none() {
                    e.handed_back = Some((t, Handback::Late));
                }
            }
        }
        self.out.outfield_fly = self.outfield.take().map(|of| {
            Box::new(Track {
                geometry_version: geometry::VERSION,
                ball_radius: self.inp.env.ball.radius,
                origin: of.origin,
                config: of.cfg,
                men: of.men.into_iter().map(|m| m.track).collect(),
            })
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two gloves in the path of one ball: the one it reaches first has it,
    /// in whatever order the men are listed.
    #[test]
    fn the_earliest_glove_has_the_ball() {
        let hit = |t: f64| Hit {
            t,
            kind: Kind::Pocket,
            point: Vec3::ZERO,
            velocity: Vec3::ZERO,
            incoming: Vec3::ZERO,
            spin: Vec3::ZERO,
        };
        assert_eq!(earliest(&[]), None);
        assert_eq!(earliest(&[(2, hit(3.02))]).map(|x| x.0), Some(2));
        let (early, late) = ((0, hit(3.011)), (1, hit(3.004)));
        assert_eq!(earliest(&[early, late]).map(|x| x.0), Some(1));
        assert_eq!(earliest(&[late, early]).map(|x| x.0), Some(1));
        let tie = [(1, hit(3.0)), (2, hit(3.0)), (0, hit(3.5))];
        assert_eq!(earliest(&tie).map(|x| x.0), Some(1));
    }

    #[test]
    fn a_parabola_gives_its_rate_and_bend() {
        let series: Vec<(f64, f64)> = (0..30)
            .map(|k| {
                let t = 2.0 + k as f64 / 60.0;
                (t, 0.3 + 0.8 * (t - 2.25) - 0.45 * (t - 2.25) * (t - 2.25))
            })
            .collect();
        let (rise, bend, span) = bend_of(&series).unwrap();
        let mid = 2.0 + 29.0 / 120.0;
        assert!((rise - (0.8 - 0.9 * (mid - 2.25))).abs() < 1e-9);
        assert!((bend + 0.9).abs() < 1e-8);
        assert!((span - 29.0 / 60.0).abs() < 1e-12);
    }

    #[test]
    fn hips_across_or_against_the_path_cost_speed() {
        assert_eq!(hip_share(1.0), 1.0);
        assert!((hip_share(0.0) - SIDE_SHARE).abs() < 1e-12);
        assert!((hip_share(-1.0) - BACK_SHARE).abs() < 1e-12);
        assert!(hip_share(0.5) > hip_share(0.0) && hip_share(0.5) < 1.0);
    }

    #[test]
    fn the_settings_parse_from_words() {
        let c = Config::parse("optical,line-loss,no-caution,weber=10,soft").unwrap();
        assert!(c.optical && c.line_loss && !c.caution && c.pacing && c.body && c.glove);
        assert!(c.soft && c.weber_pct == 10);
        let d = Config::default();
        assert!(!d.optical && !d.line_loss && d.caution && d.weber_pct == BEND_WEBER_PCT);
        assert_eq!(Config::parse("default"), Some(Config::default()));
        assert_eq!(Config::parse("wings"), None);
    }
}
