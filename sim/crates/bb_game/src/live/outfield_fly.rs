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
    /// percent of itself ([`SEEN_PCT`] by default; [`BEND_WEBER_PCT`] in
    /// the laboratory).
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
            weber_pct: SEEN_PCT,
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
pub const BEND_WEBER_PCT: u8 = 25;
/// The share the game uses [E: fitted to MLB's 2024 catches, then checked on
/// 2023; at the laboratory's 25% his doubt lasts a median 2.25 s and he
/// catches 3 to 8 points too few].
pub const SEEN_PCT: u8 = 5;
/// His glove goes to the ball from this long before it reaches him, s [E].
const REACH_S: f64 = 0.55;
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

/// Top speed sideways and backward as a share of forward. Sideways 0.62
/// (Gulin & Vučetić 2023). Backward 0.70 (Weyand et al. 2010: 6.42 against
/// 9.10 m/s, 0.71; Arata: 0.698; Postma et al. 2022: 0.68).
const SIDE_SHARE: f64 = 0.62;
const BACK_SHARE: f64 = 0.70;
/// Peak push backward as a share of forward (Postma et al. 2022: 3.35
/// against 4.58 m/s²).
const BACK_PUSH: f64 = 0.73;
/// Speed lost running with the head turned back to the ball, m/s
/// (Dysterheft et al. 2013: 0.28 m/s; MLB's going-back figure is 1 ft/s,
/// Petriello 2017).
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
    /// The tangent of the ball's elevation in his view at each tick.
    sights: VecDeque<(f64, f64)>,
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
    nearest: Option<(f64, f64, Vec3, Vec3)>,
    track: ManTrack,
}

#[derive(Clone)]
pub(super) struct Outfield {
    cfg: Config,
    origin: Vec3,
    men: Vec<Man>,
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
        let body = Skeleton::new(fd.a.height, 1.0, fd.a.throws)?;
        Some(Self {
            i,
            body,
            gait: Locomotion::new(body, fd.pos - origin, -fd.pos),
            reach: Reach::default(),
            engaged: false,
            reaching: false,
            slow: None,
            sights: VecDeque::new(),
            bend: None,
            clear: 0.0,
            lean: 0.0,
            owed: Vec3::ZERO,
            last: None,
            last_t: f64::NEG_INFINITY,
            closing: None,
            placement: None,
            take: None,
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
    fn judge(&mut self, t: f64, since: f64, weber: f64) {
        let upto = t - SIGHT_DELAY_S;
        let from = (upto - BEND_WINDOW_S.1).max(since);
        if upto - from < BEND_WINDOW_S.0 - 1e-9 {
            return;
        }
        let window: Vec<(f64, f64)> = self
            .sights
            .iter()
            .copied()
            .filter(|s| s.0 >= from - 1e-9 && s.0 <= upto + 1e-9)
            .collect();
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
        self.owed = self.owed - pay;
        let mut cut = pay + turn;
        // The foot outside the turn drives it. The inside foot is weaker.
        let hips = forward.cross(Vec3::Z);
        let outside = if cut.dot(hips) > 0.0 {
            stance.left.load
        } else {
            stance.right.load
        };
        cut = cut * (1.0 + CUT_SPREAD * (2.0 * outside - 1.0));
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

    /// The engaged outfielder's next position and velocity, in place of the
    /// ordinary step. `ball` is where the ball is now: he sees which way it
    /// lies, never where it will come down.
    pub(super) fn step(
        &mut self,
        i: usize,
        fd: &mut Fielder,
        t: f64,
        t_contact: f64,
        ball: Vec3,
    ) -> Option<(Vec3, Vec3)> {
        let cfg = self.cfg;
        let man = self.men.iter_mut().find(|m| m.i == i && m.engaged)?;
        if fd.dove || t < t_contact + fd.a.reaction || man.closing.is_some() {
            return None;
        }
        if !cfg.pacing {
            fd.be_there_by = None;
        }
        let legacy = fielder_step(fd, t, t_contact);
        let mut want = legacy.1;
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
                want = want - to_ball * (along * (1.0 - share));
                held = true;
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
        self.outfield.as_ref().is_some_and(|of| {
            of.cfg.glove
                && of.man(i).is_some_and(|m| m.engaged)
                && self.f[i].must_dive_since.is_infinite()
                && !self.f[i].will_dive.get()
        })
    }

    /// The ball is in a closing glove: it touches nothing else.
    pub(super) fn outfield_closing(&self) -> bool {
        self.outfield
            .as_ref()
            .is_some_and(|of| of.men.iter().any(|m| m.closing.is_some()))
    }

    /// Where the recorder shows a ball in a closing glove.
    pub(super) fn outfield_pocket_ball(&self) -> Option<Vec3> {
        let of = self.outfield.as_ref()?;
        let man = of.men.iter().find(|m| m.closing.is_some())?;
        let (until, offset, _) = man.closing?;
        let last = man.last?;
        let left = ((until - last.t) / contact::CLOSE_S).clamp(0.0, 1.0);
        Some(of.origin + last.pose.pocket + offset * left)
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

    /// Decide, for each outfielder, whose model runs his chase this tick.
    pub(super) fn outfield_engage(&mut self) {
        let Some(mut of) = self.outfield.take() else {
            return;
        };
        let open = self.open_fly();
        let field = self.inp.field;
        let t = self.t;
        for man in &mut of.men {
            let fd = &self.f[man.i];
            if man.closing.is_some() {
                continue;
            }
            let chasing = open
                && fd.role == Role::Chase
                && !fd.dove
                && fd.peel.is_none()
                && fd.belief.is_some()
                && fd.t_int.is_finite()
                && t >= self.inp.t_contact + fd.a.reaction;
            let clear = |p: Vec3| field.body_clearance(p.x, p.y, BODY_R).dist >= WALL_MARGIN_M;
            let back = if !chasing {
                None
            } else if !(clear(fd.pos) && clear(fd.int_pt)) {
                Some(Handback::Wall)
            } else if fd.after.is_some() {
                Some(Handback::LongShot)
            } else if fd
                .belief
                .as_ref()
                .and_then(|p| p.first_bounce())
                .is_some_and(|down| fd.t_int > down.0 + 1e-9)
            {
                Some(Handback::Hop)
            } else if fd.must_dive_since.is_finite() || fd.will_dive.get() {
                // Only his glove goes back to the ordinary model. His run stays his own.
                man.track
                    .evidence
                    .handed_back
                    .get_or_insert((t, Handback::Dive));
                None
            } else {
                None
            };
            if let Some(why) = back {
                man.track.evidence.handed_back.get_or_insert((t, why));
            }
            let engage = chasing && back.is_none();
            if engage && !matches!(man.track.evidence.handed_back, Some((_, Handback::Dive))) {
                man.track.evidence.handed_back = None;
            }
            let fd = &mut self.f[man.i];
            // The fitted loss on his line of sight is off while his own body
            // runs the chase: at once, or from when he sees the bend.
            let free = engage && !of.cfg.line_loss && (!of.cfg.caution || man.bend.is_some());
            if free && man.slow.is_none() {
                man.slow = Some((fd.a.in_slow, fd.a.back_slow));
                (fd.a.in_slow, fd.a.back_slow) = (0.0, 0.0);
            }
            if !free && let Some((in_slow, back_slow)) = man.slow.take() {
                (fd.a.in_slow, fd.a.back_slow) = (in_slow, back_slow);
            }
            if engage {
                let e = &mut man.track.evidence;
                e.engaged = Some((e.engaged.map_or(t, |x| x.0), t));
            }
            man.engaged = engage;
        }
        self.outfield = Some(of);
    }

    /// Where he sends his glove. He acts on the ball as he saw it
    /// [`SIGHT_DELAY_S`] ago and carries it on as its path was bending
    /// then. His own hands add the same keyed error as the ordinary glove
    /// test. Nothing here reads the ball's flight after that sight of it.
    fn outfield_aim(&self, man: &mut Man, origin: Vec3) -> Option<(Aim, f64)> {
        let fd = &self.f[man.i];
        let seen_t = (self.t - SIGHT_DELAY_S).max(self.inp.t_contact);
        let (b, v) = self.ball_at(seen_t);
        let h = fd.a.height;
        // He takes it as soon as it comes within a bent arm of his glove
        // shoulder, out in front of him. If it never does, where it passes
        // nearest. His body carries on as it moves now.
        let easy = TAKE_SHARE * man.body.pocket_reach();
        let forward = self.outfield_forward(man);
        let shoulder_at = Vec3::Z * (0.80 * h)
            + forward.cross(Vec3::Z) * (man.body.lateral().y * geometry::SHOULDER_HALF * h);
        // He saw how the ball's path was bending over the last
        // [`BEND_SEEN_S`] before that sight of it.
        let before = (seen_t - BEND_SEEN_S).max(self.ball_since);
        let bending = if seen_t - before > 1e-6 {
            (v - self.ball_at(before).1) * (1.0 / (seen_t - before))
        } else {
            -Vec3::Z * G
        };
        // How far his feet carry him in the next `ahead` s: he knows where
        // he means to go and how he means to get there (his own next steps,
        // as he plans them now).
        let steps = (REACH_S / DT).ceil() as usize + 1;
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
            for k in 0..=steps {
                let ahead = k as f64 * DT;
                let fall = self.t + ahead - seen_t;
                let ball = b + v * fall + bending * (0.5 * fall * fall);
                let vel = v + bending * fall;
                let shoulder = fd.pos + carry(ahead) + shoulder_at;
                let d = (ball - shoulder).norm();
                if ball.z < geometry::RIM {
                    break;
                }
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
                man.take = None;
                return None;
            };
            if ahead >= REACH_S || d > 2.0 * man.body.pocket_reach() {
                man.take = None;
                return None;
            }
            man.take = Some((point, vel, self.t + ahead));
            (point, vel, ahead)
        };
        // Set in his body now, so that his feet carry the glove to the point.
        let rel = point - carry(ahead) - fd.pos;
        let face = -vel.normalized();
        let (ex, ez) = *man
            .placement
            .get_or_insert_with(|| glove_placement(self.inp.seed, self.inp.play, fd));
        let (view, off) = self.glove_sight(man.i);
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
        target.z = target.z.max(geometry::RIM);
        Some((Aim { target, face }, ahead))
    }

    /// Once per tick after the footpaths advance: each outfielder's body
    /// follows his path, and an engaged glove is swept through the ball's
    /// flight over the elapsed tick.
    pub(super) fn advance_outfield(&mut self) {
        let Some(mut of) = self.outfield.take() else {
            return;
        };
        let (t, origin) = (self.t, of.origin);
        let radius = self.inp.env.ball.radius;
        let open = self.open_fly();
        for man in &mut of.men {
            if t <= man.last_t {
                continue;
            }
            let dt = if man.last_t.is_finite() {
                t - man.last_t
            } else {
                0.0
            };
            man.last_t = t;
            let i = man.i;
            let (pos, vel) = (self.f[i].pos, self.f[i].vel);
            let (ball, _) = self.ball_at(t);
            let watching = matches!(self.ball, Ball::Free { .. });
            if open && t >= self.inp.t_contact + self.f[i].a.reaction {
                let eye = pos + Vec3::Z * EYE_H;
                let far = m::hypot(ball.x - eye.x, ball.y - eye.y).max(0.5);
                man.sights.push_back((t, (ball.z - eye.z) / far));
                while man.sights.front().is_some_and(|s| s.0 < t - 1.0) {
                    man.sights.pop_front();
                }
                man.judge(
                    t,
                    self.inp.t_contact + self.f[i].a.reaction,
                    f64::from(of.cfg.weber_pct) / 100.0,
                );
            }
            let glove = of.cfg.glove
                && man.engaged
                && self.f[i].must_dive_since.is_infinite()
                && !self.f[i].will_dive.get();
            let aim = if man.closing.is_some() {
                man.last.map(|g| Aim {
                    target: g.pose.pocket + vel * dt,
                    face: g.glove_normal,
                })
            } else if glove {
                self.outfield_aim(man, origin).map(|a| a.0)
            } else {
                None
            };
            // He turns to watch the ball. With his glove going up he squares
            // to the way it comes and no longer turns under it.
            let facing = if let Some(a) = aim.filter(|a| level(a.face).norm_sq() > 1e-4) {
                level(a.face)
            } else if watching && (ball - pos).reject(Vec3::Z).norm_sq() > 1e-6 {
                (ball - pos).reject(Vec3::Z)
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
                    .map(|(pose, glove_normal)| Gloved {
                        t,
                        pose,
                        stance,
                        glove_normal,
                    })
            } else {
                None
            };
            man.track.ticks += 1;
            man.track.missing_poses += usize::from(man.reaching && gloved.is_none());
            let previous = if was_reaching { man.last } else { None };
            let mut in_pocket = false;
            let mut shown = ball - origin;
            if let Some((until, offset, hit)) = man.closing {
                match (previous, gloved) {
                    (Some(a), Some(b)) if until <= t => {
                        // The glove has closed: control, at the pocket.
                        let u = ((until - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
                        let point = origin + a.pose.pocket.lerp(b.pose.pocket, u);
                        let at = until.max(self.last_fact_t);
                        let stretched = level(point - pos).norm() > REACH;
                        if self.inp.record && at > a.t && at < b.t {
                            self.out.ball_track.push((at, point));
                        }
                        man.closing = None;
                        man.track.evidence.control = Some(at);
                        self.take_control(i, at, (point, hit.incoming), false, stretched, false);
                        in_pocket = true;
                        shown = b.pose.pocket;
                    }
                    (_, Some(b)) => {
                        in_pocket = true;
                        let left = ((until - t) / contact::CLOSE_S).clamp(0.0, 1.0);
                        shown = b.pose.pocket + offset * left;
                    }
                    (a, None) => {
                        // With no pose there is no evidence of closure. The
                        // ball comes out where the glove last was.
                        man.closing = None;
                        let from = a.map_or(pos + Vec3::Z * (0.6 * self.f[i].a.height), |g| {
                            origin + g.pose.pocket
                        });
                        self.note_muff(i, (from, hit.incoming), 1.0, false, true);
                        self.f[i].blocked_until = t + 0.5;
                        self.set_free_at(
                            BallState {
                                r: from,
                                v: vel,
                                w: Vec3::ZERO,
                            },
                            t,
                        );
                    }
                }
            } else if open
                && glove
                && let (Some(a), Some(b)) = (previous, gloved)
            {
                let hit = match &self.ball {
                    Ball::Free { path, .. } => path.segments.iter().find_map(|s| match s {
                        bb_physics::ground::Segment::Flight { tr, .. } => {
                            contact::sweep_gloved(&a, &b, tr, origin, radius, false)
                        }
                        _ => None,
                    }),
                    _ => None,
                };
                // How near the ball came to the middle of his glove.
                let gap = (ball - origin - b.pose.pocket).norm();
                if man.nearest.is_none_or(|n| gap < n.1) {
                    man.nearest = Some((t, gap, ball, self.ball_at(t).1));
                }
                if let Some(h) = hit {
                    man.track.evidence.hit = Some(h);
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
                    if h.kind == Kind::Pocket {
                        let u = ((h.t - a.t) / (b.t - a.t)).clamp(0.0, 1.0);
                        let offset = h.point - origin - a.pose.pocket.lerp(b.pose.pocket, u);
                        man.closing = Some((h.t + contact::CLOSE_S, offset, h));
                        in_pocket = true;
                        let left =
                            ((h.t + contact::CLOSE_S - t) / contact::CLOSE_S).clamp(0.0, 1.0);
                        shown = b.pose.pocket + offset * left;
                    } else {
                        // Off the rim or off his body: the ball stays live.
                        let frac = level(h.point - pos).norm() / REACH;
                        self.note_muff(
                            i,
                            (h.point, h.incoming),
                            frac,
                            frac > 1.0,
                            h.kind == Kind::Rim,
                        );
                        self.f[i].blocked_until = h.t + 0.5;
                        self.hop = None;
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
            let down = matches!(self.ball, Ball::Free { .. })
                && !self.ball_still_up()
                && self.ball_gen == 0;
            if down
                && man.closing.is_none()
                && man.track.evidence.hit.is_none()
                && man.track.evidence.missed.is_none()
                && let Some((at, gap, p, v)) = man.nearest.take()
                && at >= t - MISS_WITHIN_S
            {
                // It came down past a glove he had up for it to the end.
                man.track.evidence.missed = Some((at, gap));
                if gap <= man.body.pocket_reach() {
                    let frac = level(p - pos).norm() / REACH;
                    self.note_muff(i, (p, v), frac, false, false);
                    self.f[i].attempts += 1;
                }
            }
            if self.inp.record {
                let pose = gloved
                    .map(|g| g.pose)
                    .or_else(|| (!man.reaching).then(|| man.gait.runner_pose()));
                man.track.frames.push(Frame {
                    t,
                    root: pos - origin,
                    velocity: vel,
                    stance,
                    pose,
                    glove_normal: gloved.map(|g| g.glove_normal),
                    ball: shown,
                    in_pocket,
                    engaged: man.engaged,
                });
            }
            man.last = gloved;
        }
        self.outfield = Some(of);
    }

    /// Hand the measured record to the play's output.
    pub(super) fn finish_outfield(&mut self) {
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
        assert!(!d.optical && !d.line_loss && d.caution && d.weber_pct == SEEN_PCT);
        assert_eq!(Config::parse("default"), Some(Config::default()));
        assert_eq!(Config::parse("wings"), None);
    }
}
