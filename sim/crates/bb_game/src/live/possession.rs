//! Shared consequences of control, regardless of how the ball was caught.
use super::*;

impl Sim<'_> {
    /// Called once, at the instant possession begins. The preceding touch
    /// or glove contact alone cannot start a transfer or retire a runner.
    pub(super) fn take_control(
        &mut self,
        i: usize,
        at: f64,
        (b, bv): (Vec3, Vec3),
        diving: bool,
        stretched: bool,
        cutting: bool,
    ) {
        let force_at_second = self.force_pending_at_second();
        let received = matches!(self.ball, Ball::Thrown { .. }) || self.hop.is_some();
        // Only his visible job is available to runners, never the private route.
        let shown_relay = matches!(self.known_job(i).0, Role::Relay(_));
        let fd = &mut self.f[i];
        // Up off the ground first (the get-up runs from his dive, whichever attempt
        // secured the ball), then the transfer.
        // (After a stretch he has to get his balance back.)
        let up_at = if fd.dove {
            fd.ready_at.max(at)
        } else if stretched || diving {
            at + STRETCH_COST_S
        } else {
            at
        };
        fd.ready_at = up_at + fd.a.transfer;
        // What his set-up for a throw starts from (agent-models §5.5): he faces the
        // way he is running, or the ball coming to him, or the plate.
        let toward =
            |v: Vec3| (m::hypot(v.x, v.y) > FACE_MIN_MPS).then(|| Vec3::new(v.x, v.y, 0.0));
        fd.up_at = up_at;
        // Down as he takes it: diving now, or not yet up from an earlier dive (a
        // man whose get-up is over is on his feet, whatever the flag still says).
        fd.took_diving = fd.dove && up_at > at;
        fd.catch_stretched = stretched;
        fd.set_base = fd.a.transfer;
        fd.set_quick = fd.a.transfer_quick;
        fd.catch_vel = fd.vel;
        fd.catch_seen_vel = fd.vel;
        fd.two_out = holder::TwoOut::Open;
        fd.closes_in = None;
        fd.catch_heading = Some(
            toward(fd.vel)
                .or(toward(-bv))
                .unwrap_or(Vec3::new(-fd.pos.x, -fd.pos.y, 0.0)),
        );
        fd.catch_received_throw = received;
        fd.catch_shown_relay = received && shown_relay;
        fd.face = fd.catch_heading;
        if matches!(self.ball, Ball::Free { .. }) && self.out.ref_set_s.is_none() {
            // The reference play's set-up for a throw to first: the grade-50 fielder of
            // this position, from this catch (rules-spec §10.2).
            let avg = FielderAttrs::average(((fd.id & 0x7f) as usize).clamp(1, 9) - 1);
            let to = base_pos(1) - fd.pos;
            let turn = fd
                .face
                .map(|f| throwing::turn_extra_s(f, to, fd.a.throws))
                .unwrap_or(0.0);
            let su = SetUp::new(
                avg.transfer,
                turn,
                throwing::footwork_s(fd.catch_vel, to, fd.took_diving),
            );
            self.out.ref_set_s = Some(up_at - at + su.set_s);
        }
        // Having caught it, he plants: his run dies out where braking stops him, not
        // back at the spot he planned (which a running catch has carried him past).
        fd.target = stop_point(fd);
        fd.carry_to = None;
        fd.carry_stride = holder::CarryStride::Brake;
        fd.carry_touch = None;
        (fd.pivot, fd.pivot_wait_bag, fd.relayed) = (false, false, false);
        // No longer racing the ball: he brakes onto that spot.
        fd.t_int = f64::INFINITY;
        fd.approach = None;
        fd.setup = 0;
        // Nor is he in doubt where it comes down: kept, that margin (`fielder_step`)
        // stopped a man carrying a caught liner metres short of the bag (#596).
        fd.doubt_read = None;
        fd.doubt.take();
        let thrown_to = match self.ball {
            Ball::Thrown { to_base, relay, .. } => Some((to_base, relay || cutting)),
            _ => self.hop.map(|h| (h.base, false)),
        };
        self.short_hop = self
            .hop
            .take()
            .is_some_and(|h| at - h.landed < tag_throw::SHORT_HOP_S);
        if let Some((to_base, relay)) = thrown_to {
            // A receiver steps straight to the bag; a relay man stays put. Either goes
            // on quickly, already facing his next target.
            if relay {
                go_idle(fd);
            } else {
                fd.target = base_pos(to_base);
            }
            // (Taking it on the ground from a dive, he is up first.) A receiver at a
            // base has his own exchange (`base_throw_s`); the cutoff man taking a relay has his own
            // exchange, turn included (agent-models §5.5).
            fd.set_base = if relay {
                throwing::relay_s(fd.a.transfer_quick)
            } else {
                throwing::base_throw_s(fd.a.transfer_quick)
            };
            fd.ready_at = up_at + fd.set_base;
            fd.set_quick = fd.set_base;
            fd.relayed = relay;
            fd.face = None;
            if !relay && to_base == 2 && force_at_second {
                // The feed at second: a double-play pivot (agent-models §5.5). He faces
                // the way he is moving, or the feed coming to him; his pivot starts
                // when he has the bag.
                fd.pivot = true;
                fd.lane_feed =
                    throwing::lane_feed(Vec3::new(-bv.x, -bv.y, 0.0), base_pos(1) - base_pos(2));
                fd.set_base = throwing::pivot_s(fd.a.transfer_quick, fd.lane_feed);
                fd.set_quick = fd.set_base;
                let moving = (m::hypot(fd.vel.x, fd.vel.y) > PIVOT_FACE_MIN_MPS)
                    .then(|| Vec3::new(fd.vel.x, fd.vel.y, 0.0));
                fd.face = Some(moving.unwrap_or(Vec3::new(-bv.x, -bv.y, 0.0)));
                fd.pivot_wait_bag = (base_pos(2) - fd.pos).norm() >= BAG_TOUCH_M;
            }
        }
        let id = fd.id;
        self.ball = Ball::Held { by: i };
        for runner in &mut self.r {
            runner.loose_look_at = None;
        }
        self.secured_at = at;
        self.taken = Some((at, b));
        self.out.secured.push((at, id));
        self.low_catch = diving || b.z < LOW_CATCH_Z;
        if choice_trace::events_enabled() {
            let fd_snap = &self.f[i];
            let tag_gates = self
                .r
                .iter()
                .filter(|r| !r.out && !r.scored && r.overrun == OverrunPhase::None)
                .map(|r| {
                    let touch = Self::touch_s(r);
                    let nearest = (touch / BASE_L).round();
                    let on_base = self.safe_off_line(r).unwrap_or_else(|| {
                        nearest >= 1.0 && (touch / BASE_L - nearest).abs() * BASE_L < ON_BAG_TAG_M
                    });
                    let catch_to_tag_s = self.catch_to_tag_s(i, r);
                    let tag_s = catch_to_tag_s
                        + match (r.goal, r.rundown) {
                            (4, Some(_)) => rundown_tag_extra(4, 4.0 * BASE_L - r.s),
                            (4, None) => held_tag_extra_at(4),
                            _ => 0.0,
                        };
                    let rp = self.runner_pos(r);
                    choice_trace::RunnerTagGate {
                        runner: r.id,
                        start: r.start,
                        goal: r.goal,
                        on_base,
                        catch_to_tag_s,
                        tag_s,
                        tag_ready_at: self.secured_at + tag_s,
                        tag_reach_m: fd_snap.a.throw_choice.tag_reach_m,
                        tag_dist_m: self.tag_distance(r, fd_snap.pos),
                        runner_pos: [rp.x, rp.y, rp.z],
                    }
                })
                .collect();
            choice_trace::push_control(choice_trace::ControlSnap {
                play: self.inp.play,
                t: at,
                possession: self.secured_at,
                receiver: id,
                pos: [fd_snap.pos.x, fd_snap.pos.y, fd_snap.pos.z],
                vel: [fd_snap.vel.x, fd_snap.vel.y, fd_snap.vel.z],
                ball_pos: [b.x, b.y, b.z],
                ball_vel: [bv.x, bv.y, bv.z],
                thrown_to,
                tag_gates,
            });
        }
        // A ground ball not yet fair or foul is called where he touches it; taken on a
        // hop it is in the air, and any part of it over fair ground makes it fair
        // (codex stretch review P1: it was judged by its centre, as if on the ground).
        if self.no_catch_at.is_some()
            && matches!(&self.st.play, PlayState::Live(lp) if lp.fair == bb_rules::FairFoul::Pending)
        {
            self.emit(Input::BallTouched {
                t: at,
                what: Touch::Fielder {
                    x: b.x,
                    y: b.y,
                    on_ground: b.z <= self.inp.env.ball.radius + ON_GROUND_TOL_M,
                },
            });
        }
        self.emit(Input::GloveSecured {
            t: at,
            fielder: id,
            x: b.x,
            y: b.y,
        });
    }
}
