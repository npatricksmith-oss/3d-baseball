//! Direct first throws after a fair grounded ball with the bases empty.
//! The live path, the moving bodies, and the rules engine each advance once.
//! Times are seconds on the pitch clock. A miss is never a ruling.

use super::first_base_contact::{self as contact, Hit, Kind};
use super::first_base_motion::{Frame, Profile};
use super::first_base_touch::{intervals, tag};
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Evidence {
    pub ordinal: usize,
    /// First dirt contact if the receiver continued playing the hop.
    pub hop: Option<f64>,
    pub hit: Option<Hit>,
    /// First control from this pocket entry, distinct from any subsequent pickup.
    pub control: Option<f64>,
    pub receiver_touch: Option<f64>,
    pub runner_touch: Option<f64>,
    pub tag: Option<f64>,
    /// A clean throw reached the ground, wall or a backup without contact.
    pub missed: Option<f64>,
    pub recovery: Option<(f64, AgentId)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    Air,
    Closing { offset: Vec3, until: f64 },
    Held,
    Loose,
    Recovered,
}

// Once ordinary running takes over, a miss can still be corrected
// before the receiver touches first. Only the two shoe sweeps continue.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Tracking {
    Runner,
    ShoesOnly,
    Finished,
}

#[derive(Clone)]
pub(super) struct Race {
    pub(super) evidence: Evidence,
    release: f64,
    pickup_after: f64,
    phase: Phase,
    /// Recent perceived positions, only for the current uninterrupted flight.
    pub(super) looks: std::collections::VecDeque<(f64, BallState)>,
    runner_on: bool,
    tracking: Tracking,
}

// A stable ordering on simultaneous events. A touch by the runner wins
// the tie. A held touch or tag can never precede the end of closure.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Action {
    Arrive,
    Ground,
    Contact,
    EndFlight,
    Secure,
    Force,
    Tag,
    Leave,
}

impl Race {
    fn new(release: f64) -> Self {
        Self {
            evidence: Evidence {
                ordinal: 1,
                hit: None,
                hop: None,
                control: None,
                receiver_touch: None,
                runner_touch: None,
                tag: None,
                missed: None,
                recovery: None,
            },
            phase: Phase::Air,
            looks: Default::default(),
            pickup_after: release,
            release,
            runner_on: false,
            tracking: Tracking::Runner,
        }
    }

    fn measures_shoes(&self, releases: usize) -> bool {
        match self.tracking {
            Tracking::Runner => true,
            Tracking::ShoesOnly => releases == self.evidence.ordinal,
            Tracking::Finished => false,
        }
    }

    fn shoe_changes(
        &self,
        a: &Frame,
        b: &Frame,
        runner: Profile,
        actions: &mut Vec<(f64, Action)>,
    ) {
        let mut on = self.runner_on;
        let spans = intervals(a, b, runner, false);
        if on && spans.first().is_none_or(|&(start, _)| start > a.t + 1e-10) {
            actions.push((a.t, Action::Leave));
            on = false;
        }
        for (lo, hi) in spans {
            if hi < self.release {
                continue;
            }
            if !on {
                actions.push((lo, Action::Arrive));
            }
            on = hi >= b.t - 1e-10;
            if !on {
                actions.push((hi, Action::Leave));
            }
        }
    }

    fn defense(
        &self,
        a: &Frame,
        b: &Frame,
        receiver: Profile,
        from: f64,
        actions: &mut Vec<(f64, Action)>,
    ) {
        if self.evidence.receiver_touch.is_none()
            && let Some(t) = intervals(a, b, receiver, true)
                .into_iter()
                .find_map(|(start, end)| (end >= from).then_some(from.max(start)))
        {
            actions.push((t, Action::Force));
        }
        // A loose-ball pickup uses the ordinary fielding model. Never
        // sweep a tag across an unmeasured transfer into the mitt.
        if self.tracking == Tracking::Runner
            && (self.phase != Phase::Recovered || a.in_pocket)
            && self.evidence.tag.is_none()
            && self.evidence.runner_touch.is_none()
            && let Some(t) = tag(a, b, from, receiver)
        {
            actions.push((t, Action::Tag));
        }
    }
}

impl Sim<'_> {
    /// Commit at release using only the situation and available bodies.
    /// No read, landing point, eventual call or diagnostic trace is required.
    pub(super) fn begin_first_race(&mut self) {
        if !self.physical_first_base
            || self.out.released.len() != 1
            || self.bodies.is_none()
            || !matches!(
                self.ball,
                Ball::Thrown {
                    to_base: 1,
                    receiver: 2,
                    relay: false,
                    ..
                }
            )
        {
            return;
        }
        let [r] = self.r.as_slice() else { return };
        if r.start != 0 || r.out || r.scored || r.s >= BASE_L || r.last_base != 0 {
            return;
        }
        let PlayState::Live(lp) = &self.st.play else {
            return;
        };
        let forced = lp
            .runners
            .iter()
            .any(|x| x.runner == r.id && !x.out && x.forced_to == Some(1) && x.at < 1);
        if lp.fair == bb_rules::FairFoul::Fair && lp.grounded && !lp.caught && forced {
            self.race = Some(Box::new(Race::new(self.t)));
            if self.inp.record
                && let Ball::Thrown { path, .. } = &self.ball
                && let Some(pair) = self.bodies.as_mut()
            {
                pair.track.flight.clone_from(&path.knots);
            }
        }
    }

    pub(super) fn physical_flight(&self) -> bool {
        self.race
            .as_ref()
            .is_some_and(|r| matches!(r.phase, Phase::Air | Phase::Closing { .. }))
    }
    pub(super) fn awaiting_pickup(&self) -> bool {
        self.race.as_ref().is_some_and(|r| self.t < r.pickup_after)
    }
    pub(super) fn closing_mitt(&self) -> bool {
        self.race
            .as_ref()
            .is_some_and(|r| matches!(r.phase, Phase::Closing { .. }))
    }
    pub(super) fn measuring_runner(&self) -> bool {
        self.race
            .as_ref()
            .is_some_and(|r| r.tracking == Tracking::Runner)
    }
    pub(super) fn measuring_first_shoes(&self) -> bool {
        self.race
            .as_ref()
            .is_some_and(|r| r.measures_shoes(self.out.released.len()))
    }
    // A new throw ends the sweep, but if the runner's shoe already
    // landed, his centre reaching the bag isn't another arrival.
    pub(super) fn first_arrival_covered(&self, id: AgentId) -> bool {
        self.measuring_first_shoes()
            || (self
                .race
                .as_ref()
                .is_some_and(|race| race.tracking == Tracking::ShoesOnly && race.runner_on)
                && matches!(&self.st.play, PlayState::Live(lp)
                    if lp.runners.iter().any(|x| x.runner == id && x.on_base == Some(1))))
    }
    pub(super) fn owes_first(&self) -> bool {
        self.race
            .as_ref()
            .is_some_and(|r| r.tracking == Tracking::Runner && r.evidence.runner_touch.is_none())
            && self
                .r
                .iter()
                .any(|r| r.start == 0 && !r.out && !r.scored && r.s <= BASE_L)
    }
    // The runner must come back to the bag after running through it.
    pub(super) fn waiting_for_shoe(&self) -> bool {
        self.race
            .as_ref()
            .is_some_and(|race| race.measures_shoes(self.out.released.len()) && !race.runner_on)
            && self
                .r
                .iter()
                .any(|r| r.start == 0 && !r.out && !r.scored && r.goal == 1)
    }
    pub(super) fn initial_possession(&self) -> bool {
        self.race.as_ref().is_some_and(|r| {
            r.evidence.ordinal == self.out.released.len()
                && matches!(r.phase, Phase::Held | Phase::Recovered)
        })
    }
    pub(super) fn playing_first(&self, by: usize) -> bool {
        by == 2 && self.initial_possession() && self.owes_first()
    }
    /// A wide catch can leave him shuffling away. The support foot
    /// permits a hard reversal independently of possession. This only
    /// steers his next step, never the control clock or the touch.
    pub(super) fn first_shuffle_brake(&self) -> f64 {
        let planted = self
            .bodies
            .as_ref()
            .and_then(|b| b.track.last)
            .is_some_and(|f| f.receiver.left.planted || f.receiver.right.planted);
        if planted {
            self.turn_back_mps2(2)
        } else {
            BRAKE
        }
    }

    pub(super) fn return_to_first(&mut self) {
        self.f[2].turn_back_mps2 = self.first_shuffle_brake();
        self.f[2].target = base_pos(1) + self.first_return_line();
    }

    pub(super) fn protect_first_touch(&self, by: usize, r: &Runner) -> bool {
        by == 2
            && r.start == 0
            && self.initial_possession()
            && self.measuring_runner()
            && r.goal == 1
    }
    pub(super) fn note_recovery(&mut self, t: f64, id: AgentId) {
        if let Some(r) = self.race.as_mut()
            && r.phase == Phase::Loose
        {
            r.evidence.recovery = Some((t, id));
            r.phase = Phase::Recovered;
        }
    }

    /// Between body updates only the most recently completed tick is known.
    pub(super) fn carried_ball(&self) -> Option<(Vec3, Vec3)> {
        let race = self.race.as_ref()?;
        if !(matches!(race.phase, Phase::Closing { .. })
            || (self.initial_possession() && matches!(self.ball, Ball::Held { by: 2 })))
            || self.out.released.len() != race.evidence.ordinal
        {
            return None;
        }
        let track = &self.bodies.as_ref()?.track;
        let sample = track.last.as_ref()?;
        sample
            .in_pocket
            .then_some((sample.ball + track.origin, sample.receiver_velocity))
    }

    fn miss(&mut self, race: &mut Race, t: f64) {
        if let Some(h) = race.evidence.hit
            && matches!(h.kind, Kind::Receiver | Kind::Rim)
        {
            let fraction = (h.point - self.f[2].pos).reject(Vec3::Z).norm() / RECEIVE_REACH;
            self.note_muff(
                2,
                (h.point, h.incoming),
                fraction,
                fraction > 1.,
                h.kind == Kind::Rim,
            );
            if let Some(muff) = self.out.scorer_muffs.last_mut() {
                muff.t = t;
            }
        }
        // He has to react before attempting a pickup. The legacy
        // blocked_until flag would also enable a second torso collision.
        race.pickup_after = t + self.f[2].a.reaction;
        race.phase = Phase::Loose;
        if race.evidence.hit.is_none() {
            race.evidence.missed = Some(t);
        }
    }

    fn meet_throw(&mut self, race: &mut Race, h: Hit, a: &Frame, b: &Frame) {
        race.evidence.hit = Some(h);
        if self.inp.record && h.t > a.t && h.t < b.t {
            self.out.ball_track.push((h.t, h.point));
        }
        self.f[2].attempts += 1;
        if h.kind != Kind::Runner {
            self.emit(Input::BallTouched {
                t: h.t,
                what: Touch::Fielder {
                    x: h.point.x,
                    y: h.point.y,
                    on_ground: h.point.z <= self.inp.env.ball.radius + ON_GROUND_TOL_M,
                },
            });
        }
        if h.kind == Kind::Pocket {
            let offset = h.point - base_pos(1) - contact::glove_at(a, b, h.t);
            race.phase = Phase::Closing {
                offset,
                until: h.t + contact::CLOSE_S,
            };
        } else {
            self.miss(race, h.t);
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

    /// Keep the first airborne hop in the same attempt. Use the actual surface at
    /// impact, including the same keyed roughness as a loose ball. Rolls,
    /// long skips and second bounces go to the usual loose-ball model.
    fn first_hop(&self, s: BallState, at: f64) -> Option<Trajectory> {
        use bb_physics::ground::{ROLL_VZ, bounce_on, grade_at};
        let to = (base_pos(1) - s.r).reject(Vec3::Z);
        if to.norm() > bag_throw::LONG_HOP_M || to.dot(s.v) <= 0. {
            return None;
        }
        let field = self.inp.field;
        let surf = field.surface_at(s.r.x, s.r.y);
        let mut random = rng(
            self.inp.seed,
            self.inp.play,
            0x0200,
            Purpose::SurfaceBounce,
            self.bounce_k,
        );
        let tilt = (
            surf.roughness * random.truncated_normal(4.),
            surf.roughness * random.truncated_normal(4.),
        );
        let grade = grade_at(field, s);
        let up = bounce_on(self.inp.env, s, &surf, tilt, grade);
        if up.v.z - grade.dot(up.v) < ROLL_VZ {
            return None;
        }
        Some(fly_throw_in(self.inp.env, field, up, at, 15.))
    }

    /// Integrate contacts over the elapsed tick, then expose exactly this
    /// state to the recorder. Recording and the legacy call never steer it.
    pub(super) fn resolve_first(
        &mut self,
        a: &Frame,
        b: &mut Frame,
        receiver: Profile,
        runner: Profile,
    ) {
        let Some(mut race) = self.race.take() else {
            return;
        };
        let was_air = race.phase == Phase::Air;
        let origin = base_pos(1);
        // With no pose there is no evidence of closure. Release from
        // the last observed position instead of inventing possession.
        if matches!(race.phase, Phase::Closing { .. })
            && (a.receiver_pose.is_none() || b.receiver_pose.is_none())
        {
            self.miss(&mut race, a.t);
            self.set_free_at(
                BallState {
                    r: origin + a.ball,
                    v: a.receiver_velocity,
                    w: Vec3::ZERO,
                },
                a.t,
            );
        }
        let mut actions = Vec::new();
        let measure =
            race.measures_shoes(self.out.released.len()) && !self.r[0].out && !self.r[0].scored;
        if measure {
            race.shoe_changes(a, b, runner, &mut actions);
        }
        let mut incoming = None;
        let mut ground = None;
        if race.phase == Phase::Air
            && let Ball::Thrown { path, .. } = &self.ball
        {
            incoming = contact::sweep(a, b, path, origin, self.inp.env.ball.radius);
            let end = *path.last();
            if incoming.is_none()
                && end.t <= b.t
                && race.evidence.hop.is_none()
                && path.stop == Some(0)
                && let Some(hop) = self.first_hop(end.s, end.t)
            {
                ground = Some(end.s.r);
                actions.push((end.t, Action::Ground));
                race.evidence.hop = Some(end.t);
                race.looks.clear();
                self.bounce_k += 1;
                // Sweep each side of the impulse separately, even if
                // dirt and leather touch the ball in the same body tick.
                incoming = contact::sweep(a, b, &hop, origin, self.inp.env.ball.radius);
                if self.inp.record
                    && let Some(pair) = self.bodies.as_mut()
                {
                    pair.track.flight.extend_from_slice(&hop.knots);
                }
                let Ball::Thrown { path, .. } = &mut self.ball else {
                    unreachable!()
                };
                // Keep both velocities at the bounce and the original
                // release for the receiver's elapsed observation time.
                path.knots.extend(hop.knots);
                path.stop = hop.stop;
            }
            if let Some(h) = incoming {
                actions.push((h.t, Action::Contact));
            } else if let Ball::Thrown { path, .. } = &self.ball
                && path.last().t <= b.t
            {
                actions.push((path.last().t, Action::EndFlight));
            }
        }
        let first_hold = match race.phase {
            Phase::Closing { until, .. } if until <= b.t => Some(until),
            Phase::Held | Phase::Recovered
                if matches!(self.ball, Ball::Held { by: 2 })
                    && self.out.released.len() == race.evidence.ordinal =>
            {
                Some(self.secured_at.max(a.t))
            }
            _ => None,
        };
        if let Some(from) = first_hold {
            if matches!(race.phase, Phase::Closing { .. }) {
                actions.push((from, Action::Secure));
            }
            if measure {
                race.defense(a, b, receiver, from, &mut actions);
            }
        }
        actions.sort_by(|(t, k), (u, l)| t.total_cmp(u).then(k.cmp(l)));
        for (time, action) in actions {
            if self.done {
                break;
            }
            let t = time.max(race.release).max(self.last_fact_t);
            match action {
                Action::Arrive | Action::Leave if self.r[0].out => continue,
                Action::Arrive => {
                    race.runner_on = true;
                    race.evidence.runner_touch.get_or_insert(t);
                    self.r[0].last_base = 1;
                    self.emit(Input::BaseTouched {
                        t,
                        agent: runner.id,
                        base: 1,
                        holding_ball: false,
                    });
                }
                Action::Leave => {
                    race.runner_on = false;
                    self.emit(Input::BaseLeft {
                        t,
                        agent: runner.id,
                        base: 1,
                    });
                }
                Action::Ground => {
                    let p = ground.unwrap();
                    self.emit(Input::BallTouched {
                        t,
                        what: Touch::Ground { x: p.x, y: p.y },
                    });
                }
                Action::Contact => self.meet_throw(&mut race, incoming.unwrap(), a, b),
                Action::EndFlight => {
                    self.end_thrown(true);
                    self.miss(&mut race, time);
                }
                Action::Secure => {
                    let hit = race.evidence.hit.unwrap();
                    let point = contact::glove_at(a, b, t) + origin;
                    let stretched =
                        (point - origin - b.receiver_root).reject(Vec3::Z).norm() > RECEIVE_REACH;
                    if self.inp.record && t > a.t && t < b.t {
                        self.out.ball_track.push((t, point));
                    }
                    race.phase = Phase::Held;
                    race.evidence.control = Some(t);
                    self.take_control(2, t, (point, hit.incoming), false, stretched, false);
                }
                Action::Force if !self.r[0].out => {
                    race.evidence.receiver_touch = Some(t);
                    self.emit_with_pair(
                        Input::BaseTouched {
                            t,
                            agent: receiver.id,
                            base: 1,
                            holding_ball: true,
                        },
                        Some((a, b)),
                    );
                }
                Action::Tag if !self.r[0].out && race.evidence.runner_touch.is_none() => {
                    race.evidence.tag = Some(t);
                    self.emit_with_pair(
                        Input::TagContact {
                            t,
                            fielder: receiver.id,
                            runner: runner.id,
                            holding_ball: true,
                        },
                        Some((a, b)),
                    );
                }
                _ => {}
            }
        }
        // Decide once at the handoff. A correction must not switch off
        // the receiver's later plant or allow a second arrival at centre.
        if self.r[0].out || self.r[0].scored {
            race.tracking = Tracking::Finished;
        } else if race.tracking == Tracking::Runner && self.r[0].s > BASE_L + 0.8 {
            race.tracking = if race.evidence.runner_touch.is_none() {
                Tracking::ShoesOnly
            } else {
                Tracking::Finished
            };
        }
        let backup = race.phase == Phase::Air
            && !self.done
            && matches!(&self.ball,Ball::Thrown{path,..} if {
                let (p,v)=path.at(b.t);
                (p-self.f[2].pos).dot(v.reject(Vec3::Z).normalized())>RECEIVE_REACH
            });
        let attached = match race.phase {
            Phase::Recovered if self.secured_at >= b.t => None,
            Phase::Closing { offset, until } => {
                Some(offset * ((until - b.t) / contact::CLOSE_S).clamp(0., 1.))
            }
            Phase::Held | Phase::Recovered
                if matches!(self.ball, Ball::Held { by: 2 })
                    && self.out.released.len() == race.evidence.ordinal =>
            {
                Some(Vec3::ZERO)
            }
            _ => None,
        };
        self.race = Some(race);
        if backup {
            // Backups can intercept the original trajectory after it has
            // passed the receiver. Never re-enter his old reach check.
            self.try_captures();
            if !matches!(self.ball, Ball::Thrown { .. }) {
                let r = self.race.as_mut().unwrap();
                r.evidence.missed = Some(self.t);
                r.phase = Phase::Loose;
                if let Ball::Held { by } = self.ball {
                    self.note_recovery(self.t, self.f[by].id);
                }
            }
        }
        if self.inp.record
            && let Some(race) = self.race.as_deref()
            && let Some(pair) = self.bodies.as_mut()
        {
            if was_air && let Some(hit) = race.evidence.hit {
                pair.track.record_impact(hit);
            }
            if race.phase == Phase::Loose
                && let Ball::Free { path, .. } = &self.ball
                && (was_air || path.t_start() > a.t)
            {
                pair.track.record_loose(path);
            }
        }
        // A miss can put the ball on the ground partway through this
        // interval. Send that bounce before the next runner position
        // advances the rules clock to the end of the tick.
        if !self.done && matches!(self.ball, Ball::Free { .. }) && self.ball_since >= a.t {
            self.ball_facts();
        }
        b.held = matches!(self.ball, Ball::Held { .. });
        b.airborne_throw =
            matches!(self.ball, Ball::Thrown { .. }).then_some(self.out.released.len());
        if let Some(offset) = attached
            && let Some(pose) = b.receiver_pose
        {
            b.in_pocket = true;
            b.airborne_throw = None;
            b.ball = pose.pocket + offset;
        } else {
            b.ball = match self.taken {
                Some((t, at)) if b.held && t == b.t => at - origin,
                _ => self.ball_at(b.t).0 - origin,
            };
        }
    }
}
