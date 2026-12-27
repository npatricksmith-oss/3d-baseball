//! A4: one comparison of legal carries and throws. Only current public motion,
//! known rules/outs and the holder's own timing models enter these estimates.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct HolderOption {
    pub runner: usize,
    pub base: u8,
    pub carry: bool,
    pub force: bool,
    pub through: bool,
    pub receiver: usize,
    pub runner_at: f64,
    pub ball_at: f64,
    pub set_ball_at: f64,
    pub direct_at: f64,
    pub via_at: f64,
    pub receiver_at: f64,
    pub distance: f64,
    pub p_out: f64,
    pub weight: f64,
    pub value: f64,
    pub continuation: Option<(f64, f64)>, // (p(second force), completion time)
    /// A carry: whether he runs across the bag or slows onto it, and how he moves as he
    /// touches it (`Sim::carry_run`).
    pub crosses: bool,
    pub bag_vel: Vec3,
}

/// Two options whose values differ by less than this are the same play to a fielder, value
/// (out probability times weight) [E, unsourced]. Past a second in hand `p_out` saturates, so
/// two near-certain outs differ only in the seventh decimal and a 1e-9 tie let that noise
/// pick a toss to the pitcher from a first baseman a metre from the bag (seed 22 play 39). Two
/// points of out probability (scaled by the weight of the out) are below what a fielder can
/// tell apart; at 0.99 against 0.999 he takes the play he does not have to throw.
pub(super) const NEAR_TIE_VALUE: f64 = 0.02;

/// How much more another play must be worth, in outs (scaled by the weight of the out as
/// [`NEAR_TIE_VALUE`] is), before a man who is on his way to a bag with the ball gives that up
/// [E, unsourced]. Closing on the bag his chance there moves a point or two from tick to tick;
/// a third baseman with two out ran 7 m at third and, 3 m from it with a sure out, threw across
/// the diamond (Nathan's saved play 5593/56, #151, #362).
pub(super) const KEEP_CARRY_VALUE: f64 = 0.1;

/// The index of the option to play among `options` (each paired with its index in the caller's
/// list). The band is measured from the best value over ALL of them, not pairwise, so a chain of
/// carries each within [`NEAR_TIE_VALUE`] of the last cannot drift past the band from the best
/// (the band is not a strict ordering). Options within [`NEAR_TIE_VALUE`] of the weight of that
/// best are the same play to a fielder: the carry (his own feet, no throw to miss, no receiver
/// to be there) goes first, then the larger margin; a real gap in value decides.
pub(super) fn pick<'a>(options: impl Iterator<Item = (usize, &'a HolderOption)> + Clone) -> Option<usize> {
    let best = options.clone().fold(None, |b: Option<&HolderOption>, (_, o)| if b.is_none_or(|b| o.value > b.value) { Some(o) } else { b })?;
    let mut pick: Option<(usize, &HolderOption)> = None;
    for (i, o) in options {
        if best.value - o.value > NEAR_TIE_VALUE * best.weight {
            continue;
        }
        let wins = pick.is_none_or(|(_, cur)| {
            if o.carry != cur.carry { o.carry } else { o.runner_at - o.ball_at > cur.runner_at - cur.ball_at }
        });
        if wins {
            pick = Some((i, o));
        }
    }
    pick.map(|(i, _)| i)
}

/// A holder's two-out choice between the routine out at first and the force at second.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum TwoOut {
    /// He has not had to choose yet: he weighs it afresh.
    Open,
    /// The moment came. The base he chose, or none if he did not have both plays then.
    Settled(Option<u8>),
}

impl TwoOut {
    /// Settles the choice if it is still open. Whether it did.
    pub(super) fn settle(&mut self, base: Option<u8>) -> bool {
        let open = *self == TwoOut::Open;
        if open {
            *self = TwoOut::Settled(base);
        }
        open
    }
}

#[derive(Clone, Copy)]
pub(super) struct ThrowRace {
    pub direct: f64,
    pub via: f64,
    pub relay: Option<usize>,
    pub receiver: usize,
    pub receiver_at: f64,
    pub ball_at: f64,
    pub set_ball_at: f64,
    pub through: bool,
}

/// How he approaches his bag, then the steps after a force touch with no throw left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CarryStride {
    Brake,
    Cross,
    RunOn,
}

impl CarryStride {
    pub(super) fn approach(crosses: bool) -> Self {
        if crosses { Self::Cross } else { Self::Brake }
    }
}

/// The most a carry is stepped, s; beyond it he is taken at top speed. (No carry chosen takes as
/// long: a fielder covers 20 m in it.)
const CARRY_STEP_CAP_S: f64 = 4.0;

/// The movement step of a man running to touch `bag` with the ball (agent-models §5.5, A4): flat
/// out across it, or slowing to stop on it. One rule for the world and his own estimate of it.
pub(super) fn carry_step(
    pos: Vec3,
    vel: Vec3,
    bag: Vec3,
    a: &FielderAttrs,
    turn_back: f64,
    crosses: bool,
) -> (Vec3, Vec3) {
    let there = m::hypot(bag.x - pos.x, bag.y - pos.y) <= BAG_TOUCH_M;
    plant_step(pos, vel, bag, turn_back)
        .unwrap_or_else(|| step_toward(pos, vel, bag, a, !crosses || there, 0.0, f64::INFINITY))
}

impl Sim<'_> {
    /// Existing direct/relay timing, evaluated only AFTER destination admission.
    /// Also used for the unchanged no-play return to second.
    pub(super) fn throw_race(&self, by: usize, base: u8) -> ThrowRace {
        let fd = &self.f[by];
        // The cutoff man lined up in the throw as the holder knows him (`men_in_throw`: the job
        // for this base, between him and the base, on its line; `seen`: a job taken in the last
        // `CALL_HEARD_S` is not yet known, Codex fielder-communication recheck P1-1): the relay
        // route through him; and the direct throw must pass him low (`cutoff_out`, agent-models
        // §5.5). With two (the double cut, §5.7: the relay man and the first baseman behind
        // him), the nearer of them: his throw goes to the relay man, and the relay man's to the
        // first baseman. A man off the line is never the route (Opus double-cut review P3-1).
        // With nobody lined up for this base, a man on its line with a cutoff job for another
        // base may be, by time alone: the ball back to second with no play, through the relay
        // man lined up toward home, who stands on that line for a ball to centre (§5.7, "the
        // quicker way"); the throw is not kept low for him.
        let nearest = |men: Vec<usize>| men.into_iter().min_by(|&a, &c| (self.f[a].pos - fd.pos).norm().total_cmp(&(self.f[c].pos - fd.pos).norm()).then(a.cmp(&c)));
        let between = nearest(self.men_in_throw(Some(by), fd.pos, base)).or_else(|| nearest(self.lined_in_throw(Some(by), fd.pos, base, true)));
        let relay = between;
        let cut = self.cut_seen(Some(by), fd.pos, base);
        let release = |target: Vec3, at: f64| {
            let su = self.set_up_for(by, target);
            let t = at
                .max(fd.up_at + su.earliest_s)
                .max(self.carry_touch_ready(by, target));
            (
                t,
                self.release_speed(by, target, &su, su.hurry(t - fd.up_at)),
            )
        };
        // With a cutoff man in the throw it must pass him low enough to be cut (agent-models
        // §5.5): the cuttable throw, by the throw and bounce physics.
        let receiver = self.receiver_for(by, base);
        let mut aim = self.feed_aim(by, base_pos(base), Some(receiver));
        if fd.pivot && base == 1 && self.force_pending_at(1) {
            // The double play's throw on: he throws to the glove of a man stretched toward him.
            let set_at = self.cover_reach(receiver, 1, self.t, BAG_TOUCH_M).0;
            aim = aim
                + (fd.pos - aim).normalized()
                    * self.stretch_lead(
                        set_at,
                        self.t + throw_time(THROW_EFFORT * fd.a.arm, (fd.pos - aim).norm()),
                    );
        }
        let flip = self.flip_feed(by, base_pos(base));
        let direct = |at: f64| {
            if let Some(toss) = flip {
                return at
                    .max(fd.up_at + toss.set_up.set_s)
                    .max(self.carry_touch_ready(by, base_pos(base)))
                    + toss.flight_s;
            }
            let (t, v) = release(base_pos(base), at);
            t + self.leg_time(fd.pos, aim, v, cut)
        };
        let via = |at| {
            let Some(i) = between else { return f64::INFINITY };
            let rp = self.return_aim(by, i, base, 1.0);
            let (t, v) = release(rp, at);
            t + self.leg_time(fd.pos, rp, v, Cut::No)
                + throwing::relay_s(self.f[i].a.transfer_quick)
                + self.leg_time(
                    rp,
                    base_pos(base),
                    THROW_EFFORT * self.f[i].a.arm * infield_share(i, rp, base),
                    Cut::No,
                )
        };
        let d = direct(self.t);
        let v = via(self.t);
        // The route: time, and what each route's throws are likely to cost the man taking them
        // off line (agent-models §5.5): one long throw misses by more than two short ones.
        // (A man lined up for another base: by time alone, as before.)
        let through = between.is_some_and(|i| {
            if cut == Cut::No {
                return v < d;
            }
            let rp = self.return_aim(by, i, base, 1.0);
            let miss_direct = miss_cost_s((base_pos(base) - fd.pos).norm(), fd.a.arm_sigma);
            let miss_via = miss_cost_s((rp - fd.pos).norm(), fd.a.arm_sigma) + miss_cost_s((base_pos(base) - rp).norm(), self.f[i].a.arm_sigma);
            // From deep, prefer the shorter throws within one race spread.
            // A clear time advantage still sends the throw straight through.
            let edge = if by >= 6 && self.deep_ball(fd.pos) { RACE_SIGMA_S } else { 0.0 };
            v.is_finite() && v + miss_via < d + miss_direct + edge
        });
        let leg = if through { self.return_aim(by, relay.unwrap(), base, 1.0) } else { base_pos(base) };
        let at_set = (fd.up_at + self.set_up_for(by, leg).set_s).max(self.carry_touch_ready(by, leg)).max(self.t);
        // When the man covering a force base gets there: he crosses it unless he is early for
        // the throw by *his* belief of it (agent-models §5.3, §5.5), which the holder works out
        // as the man does, from what the man sees of him (`feed_seen`; Opus dp-cover review
        // P3-2: timed to the holder's own hurried release, the man was believed 0.1 s sooner
        // than he came).
        let arrives = if through { v } else { d };
        let feed = self.feed_expected(by, base);
        let receiver_at = self.receiver_ready(receiver, base, feed);
        // A force is made at the touch: a man who takes the throw short of the bag has the out
        // when he gets to it (as a carry is timed to the touch radius).
        let touch_at = if self.force_pending_at(base) { self.cover_reach(receiver, base, feed, BAG_TOUCH_M).0 } else { f64::NEG_INFINITY };
        ThrowRace {
            direct: d,
            via: v,
            relay,
            receiver,
            receiver_at,
            through,
            ball_at: arrives.max(receiver_at).max(touch_at) + 0.05,
            set_ball_at: (if through { via(at_set) } else { direct(at_set) }).max(receiver_at).max(touch_at) + 0.05,
        }
    }

    /// Whether runner `k` still has to go back to the base he started on: he was off it at the
    /// catch and has not touched it since (OBR 5.09(b)(5)). Everyone sees all of this.
    pub(super) fn owes_retouch(&self, k: usize) -> bool {
        let r = &self.r[k];
        let Some(call) = self.caught_at else {
            return false;
        };
        let retouch = |f: &Input| {
            matches!(f, Input::BaseTouched { t, agent, base, holding_ball: false }
                if *t >= call && *agent == r.id && *base == r.start)
        };
        (1..=3).contains(&r.start)
            && r.off_base_at_catch
            && !r.out
            && !self.out.facts.iter().any(retouch)
    }

    /// How long runner `k` needs to get back to the base he started on, as a fielder judges it
    /// from where he is and how he is moving: a typical runner, who carries on as he is until he
    /// has seen the catch (`RUNNER_CATCH_CALL_REACT_S` after it), then has to stop if he is
    /// still going the other way.
    pub(super) fn retouch_eta(&self, k: usize) -> f64 {
        let r = &self.r[k];
        let off = r.s - r.start as f64 * BASE_L;
        let back = (-off.signum() * r.direction * r.v).min(TYPICAL_RUNNER_SPEED);
        let aware = self.caught_at.unwrap_or(self.t) + RUNNER_CATCH_CALL_REACT_S;
        let unaware = (aware - self.t).max(0.0);
        let left = off.abs() - back * unaware;
        if r.shuffling && back < 0.0 {
            // Still in his shuffle, as anyone can see: he plants and goes.
            let stop = self.stop_rate(k);
            let drift = back * back / (2.0 * stop);
            let run = runner_time_from(left + drift, 0.0, TYPICAL_RUNNER_SPEED, RUNNER_TAU);
            return unaware - back / stop + run;
        }
        unaware + runner_time_from(left, back, TYPICAL_RUNNER_SPEED, RUNNER_TAU)
    }

    /// When a man who carries the ball to a base as `option` says lets it go from there for base
    /// `next`, as he judges it, and how fast he throws it. He fielded it himself, so he keeps his
    /// original set-up clock while running to the bag and owes only the plant and turn from his
    /// motion at the touch (no fresh pivot or catch-to-release transfer; agent-models §5.5–§5.6,
    /// dp-cover review P2-2), and `delay` for a runner who slides in on him.
    fn carried_release(
        &self,
        by: usize,
        option: &HolderOption,
        next: u8,
        delay: f64,
    ) -> (f64, f64) {
        let fd = &self.f[by];
        let to = base_pos(next) - base_pos(option.base);
        let turn = fd
            .face
            .map(|face| throwing::turn_extra_s(face, to, fd.a.throws))
            .unwrap_or(0.0);
        let footwork = throwing::footwork_s(fd.catch_vel, to, fd.took_diving);
        let drift = if fd.took_diving {
            f64::INFINITY
        } else {
            throwing::off_line_mps(fd.catch_vel, to)
        };
        let su = if fd.relayed {
            SetUp::relay(
                fd.set_base,
                throwing::exchange_footwork_s(fd.catch_vel, to, fd.took_diving),
            )
        } else {
            SetUp::routine(fd.set_base, fd.set_quick, turn, footwork).with_drift(drift)
        };
        let post_touch = carry_touch_extra_s(option.bag_vel, fd.face, to, fd.a.throws);
        let release_at = (option.ball_at + post_touch + delay).max(fd.up_at + su.earliest_s);
        let hurry = su.hurry(release_at - fd.up_at);
        (
            release_at,
            self.release_speed(by, base_pos(next), &su, hurry),
        )
    }

    /// First base, then second (agent-models §5.6): a man who steps on first with the ball takes
    /// the force off the runner from first, who can still be tagged at second. His chance of
    /// that out too, and when the tag is made: he lets the ball go after the touch, and the man
    /// at second catches it and tags a runner who is seen to run there.
    fn tag_after_first(&self, by: usize, option: &HolderOption) -> Option<(f64, f64)> {
        let choice = self.f[by].a.throw_choice;
        let runner = self.r.iter().find(|r| {
            r.start == 1
                && !r.out
                && !r.scored
                && r.s < 2.0 * BASE_L
                && visible_target(r, choice) == Some(2)
        })?;
        let runner_at = self.t + runner_eta_to(runner.s, 2, runner.v);
        let (release_at, speed) = self.carried_release(by, option, 2, 0.0);
        let arrives = release_at + throw_time(speed, (base_pos(2) - base_pos(1)).norm());
        let receiver = self.receiver_for(by, 2);
        let tag = self.f[receiver].a.tag_apply_s + crate::play::tag_extra_at(2);
        let ball_at = arrives.max(self.receiver_ready(receiver, 2, arrives)) + 0.05 + tag;
        Some((phi((runner_at - ball_at) / RACE_SIGMA_S), ball_at))
    }

    /// Whether a runner who is seen on his way home will be there before `t`.
    fn home_before(&self, params: throwing::ChoiceParams, t: f64) -> bool {
        self.r.iter().any(|r| {
            !r.out
                && !r.scored
                && visible_target(r, params) == Some(4)
                && self.t + runner_eta_to(r.s, 4, r.v) < t
        })
    }

    /// One subsequent out: the force at first, or after a carry to first the tag at second
    /// ([`Self::tag_after_first`]). The force at first survives a force elsewhere; retiring the
    /// batter first removes it. No private intention or future physical path is read.
    fn force_continuation(&self, by: usize, option: &HolderOption) -> Option<(f64, f64)> {
        if self.st.outs >= 2 || !option.force {
            return None;
        }
        if option.base <= 1 {
            return option.carry.then(|| self.tag_after_first(by, option)).flatten();
        }
        let fd = &self.f[by];
        let batter = self.r.iter().find(|r| r.start == 0 && !r.out && !r.scored && r.overrun == OverrunPhase::None)?;
        if visible_target(batter, fd.a.throw_choice) != Some(1) {
            return None;
        }
        let runner_at = self.t + runner_eta(BASE_L - batter.s, batter.v);
        // Estimate the runner's remaining distance at the *prospective*
        // force from visible motion. Never consult his goal or actual ETA.
        let runner = &self.r[option.runner];
        let speed_now = runner.direction * runner.v;
        let delay = if option.base == 2
            && throwing::sliding_into_second(
                (option.runner_at - option.ball_at) * speed_now,
                speed_now,
            ) {
            throwing::PIVOT_SLIDE_DELAY_S
        } else {
            0.0
        };
        let (next_holder, release_at, speed) = if option.carry && !fd.pivot_wait_bag {
            let (release_at, speed) = self.carried_release(by, option, 1, delay);
            (by, release_at, speed)
        } else if option.base == 2 {
            // A double-play pivot at second (a thrown feed, or a feed receiver stepping onto
            // second to start his pivot), by the same model as the world's (agent-models §5.5).
            let pivot = if option.carry { by } else { option.receiver };
            let pf = &self.f[pivot];
            let bag = base_pos(2);
            // (The out's margin, 0.05 s, is no part of his turn: that starts at the catch.)
            let caught_at = option.ball_at - 0.05;
            // He gets the bag at the later of the feed's arrival and his own arrival there, by
            // the movement he will make (`cover_reach`, timed to this feed; `carry_run` for a
            // feed receiver stepping onto it).
            let (t_bag, arriving) = if (bag - pf.pos).norm() < BAG_TOUCH_M {
                (
                    if option.carry {
                        option.ball_at
                    } else {
                        caught_at
                    },
                    None,
                )
            } else if option.carry {
                (option.ball_at, Some(option.bag_vel))
            } else {
                let (t_touch, v_touch) = self.cover_reach(pivot, 2, caught_at, BAG_TOUCH_M);
                (
                    caught_at.max(t_touch),
                    (t_touch + 0.3 >= caught_at).then_some(v_touch),
                )
            };
            (
                pivot,
                self.pivot_release(pivot, fd.pos, t_bag, arriving) + delay,
                THROW_EFFORT * pf.a.arm * throwing::PIVOT_SHARE,
            )
        } else {
            let next = &self.f[option.receiver];
            (
                option.receiver,
                option.ball_at + throwing::base_throw_s(next.a.transfer_quick),
                THROW_EFFORT
                    * next.a.arm
                    * infield_share(option.receiver, base_pos(option.base), 1),
            )
        };
        let receiver = self.receiver_for(next_holder, 1);
        let arrives = release_at + throw_time(speed, (base_pos(1) - base_pos(option.base)).norm());
        // The force at first is his touch of the bag with the ball (`throw_race`'s rule).
        let mut there = self.cover_reach(receiver, 1, arrives, BAG_TOUCH_M).0;
        // A first baseman who throws to second can go back and take the return throw himself.
        if by == 2 && !option.carry {
            there = there.min(self.cover_reach(by, 1, arrives, BAG_TOUCH_M).0);
        }
        let short = self.stretch_lead(there, arrives) / speed;
        let ball_at = (arrives - short).max(there) + 0.05;
        Some((phi((runner_at - ball_at) / RACE_SIGMA_S), ball_at))
    }

    /// How far in front of first base the man taking the return throw of a double play has his
    /// glove (agent-models §5.8), m: his full stretch if he can be set on the bag, from
    /// `set_at`, a stretch's time before the ball gets there at `ball_at`; else nothing.
    fn stretch_lead(&self, set_at: f64, ball_at: f64) -> f64 {
        if set_at + BAG_STRETCH_S <= ball_at {
            RECEIVE_REACH + BAG_STRETCH_GAIN_M
        } else {
            0.0
        }
    }

    /// Whether the feed to pivot man `pivot` comes up the runner's lane (agent-models §5.5): the
    /// one he took, once he has it, else a throw from `feed_from`.
    fn lane_feed_to(&self, pivot: usize, feed_from: Vec3) -> bool {
        match self.ball {
            Ball::Held { by } if by == pivot => self.f[pivot].lane_feed,
            _ => throwing::lane_feed(feed_from - base_pos(2), base_pos(1) - base_pos(2)),
        }
    }

    /// When the pivot man at second lets the ball go for first, as a teammate judges it
    /// (agent-models §5.5): he has the bag at `t_bag`; still `arriving` at it, he takes it moving
    /// with that velocity (braking onto it, or crossing it, by the movement law: `cover_reach`)
    /// and faces the way he moves (faster than `PIVOT_FACE_MIN_MPS`), else the feed; already
    /// there, he stands facing the feed from `feed_from`. His `Transfer` is known to his
    /// teammates.
    pub(super) fn pivot_release(&self, pivot: usize, feed_from: Vec3, t_bag: f64, arriving: Option<Vec3>) -> f64 {
        let pf = &self.f[pivot];
        let bag = base_pos(2);
        let to_first = base_pos(1) - bag;
        let feed_face = Vec3::new(feed_from.x - bag.x, feed_from.y - bag.y, 0.0).normalized();
        let (face, vel) = match arriving {
            Some(v) => {
                let v = Vec3::new(v.x, v.y, 0.0);
                (if v.norm() > PIVOT_FACE_MIN_MPS { v.normalized() } else { feed_face }, v)
            }
            None => (feed_face, Vec3::ZERO),
        };
        let su = SetUp::pivot(
            throwing::pivot_s(pf.a.transfer_quick, self.lane_feed_to(pivot, feed_from)),
            throwing::turn_extra_s(face, to_first, pf.a.throws),
            throwing::exchange_footwork_s(vel, to_first, false),
        );
        t_bag + su.set_s
    }

    /// With two out, an infielder with both the batter at first and the force at second to play:
    /// the base he takes (agent-models §5.6). Either out ends the inning, and with time in hand
    /// at both their chances are the same to him. The one at first is the routine throw, so
    /// while it is sure he takes the force only when that is sure too and clearly the easier
    /// out (`two_out_force_sooner_s`), carried or thrown. The choice is
    /// made once ([`TwoOut`]): his times change as he gets set, his mind does not, unless the
    /// out he chose is no longer a play. `None`: no such choice, the value rule decides.
    pub(super) fn two_out_base(
        &self,
        by: usize,
        options: &[HolderOption],
        playable: impl Fn(&HolderOption) -> bool,
    ) -> Option<u8> {
        if self.st.outs < 2 || by >= 6 {
            return None;
        }
        let at = |b: u8| options.iter().filter(move |o| o.force && o.base == b);
        if !at(1).any(&playable) || !at(2).any(&playable) {
            return None;
        }
        match self.f[by].two_out {
            TwoOut::Settled(chosen) => chosen,
            TwoOut::Open => {
                // How easy an out is does not hang on how softly he means to toss it.
                let soft = |b| {
                    self.flip_feed(by, base_pos(b))
                        .map_or(0.0, |toss| toss.later_s.max(0.0))
                };
                let soonest_sure = |b| {
                    let soft = soft(b);
                    at(b)
                        .filter(|o| o.runner_at - o.ball_at >= SAFE_MARGIN_S)
                        .map(|o| o.ball_at - if o.carry { 0.0 } else { soft })
                        .min_by(f64::total_cmp)
                };
                let first = soonest_sure(1)?;
                let sooner = self.f[by].a.throw_choice.two_out_force_sooner_s;
                let easier = soonest_sure(2).is_some_and(|second| second + sooner <= first);
                Some(if easier { 2 } else { 1 })
            }
        }
    }

    pub(super) fn holder_options(&self, by: usize) -> Vec<HolderOption> {
        let fd = &self.f[by];
        let params = fd.a.throw_choice;
        // Only the inning's end can keep a runner on his way home from scoring.
        let run_coming = self
            .r
            .iter()
            .any(|r| !r.out && !r.scored && visible_target(r, params) == Some(4));
        let mut options = Vec::new();
        for (k, r) in self.r.iter().enumerate() {
            if r.out || r.scored || r.overrun != OverrunPhase::None {
                continue;
            }
            // Crucially, route/receiver optimization cannot invent a destination. A runner the
            // catch found off his base has to go back to it, whichever way he is moving and
            // while he still stands in his lead: everyone knows where the play on him is.
            let appeal = self.owes_retouch(k);
            let target = if appeal {
                Some(r.start)
            } else {
                visible_target(r, params)
            };
            let Some(base) = target else { continue };
            let eta = if appeal {
                self.retouch_eta(k)
            } else {
                runner_eta_to(r.s, base, r.v)
            };
            let runner_at = self.t + eta;
            let force = self.forced(k) && base == r.start + 1 && r.s < base as f64 * BASE_L;
            let target = base_pos(base);
            let distance = (target - fd.pos).norm();
            let race = self.throw_race(by, base);
            let pivot_gate = if self.dp_turn_risk_free() && base > 1 {
                PIVOT_MIN_P
            } else {
                RACE_MIN_P
            };
            let playable = |chance: &(f64, f64)| chance.0 > pivot_gate;
            let option = |carry: bool, crosses, bag_vel, ball_at, set_ball_at| {
                let p_out = phi((runner_at - ball_at) / RACE_SIGMA_S);
                let weight = self.out_weight(k, base);
                let mut option = HolderOption {
                    runner: k,
                    base,
                    carry,
                    force,
                    through: !carry && race.through,
                    receiver: if carry { by } else { race.receiver },
                    runner_at,
                    ball_at,
                    set_ball_at,
                    direct_at: race.direct,
                    via_at: race.via,
                    receiver_at: race.receiver_at,
                    distance,
                    p_out,
                    weight,
                    value: p_out * p_out * weight,
                    continuation: None,
                    crosses,
                    bag_vel,
                };
                option.continuation = self.force_continuation(by, &option);
                // Only a second out whose throw would be attempted (the pivot man's own gate:
                // `PIVOT_MIN_P` when the turn risks nothing, else `RACE_MIN_P`) adds to the value
                // (Gemini A4 review P1-2).
                if let Some((p_second, second_at)) = option.continuation.filter(playable) {
                    // A run that comes home before a tag at second counts (OBR 5.08(a)).
                    let saves_run =
                        run_coming && (base > 1 || !self.home_before(params, second_at));
                    let mut w_second = match self.st.outs {
                        0 => 0.9,
                        _ if saves_run => RUN_SAVING_SECOND_OUT_W,
                        _ => 1.0,
                    };
                    if base == 1 {
                        // The same two men are out in either order, so both orders are worth the
                        // same in all: the runner from first counts for what the batter did not.
                        w_second += out_weight_at(2, self.st.outs, true) - weight;
                    }
                    option.value +=
                        params.continuation_weight * p_out * p_out * p_second * p_second * w_second;
                }
                option
            };
            let carry_ready = if fd.dove { fd.ready_at } else { fd.up_at };
            // Touching his base with the ball is enough on a runner who has not retouched it
            // (OBR 5.09(b)(5)), as it is for a force: no tag.
            let touch = force || appeal;
            let carry_tag = if touch {
                0.0
            } else {
                fd.a.tag_apply_s + crate::play::held_tag_extra_at(base)
            };
            // No run gets him there sooner than this.
            let soonest = self.t.max(carry_ready)
                + run_time_to(self.inp.field, fd, target, BAG_TOUCH_M)
                + carry_tag;
            let throw_tag = if touch {
                0.0
            } else {
                self.f[race.receiver].a.tag_apply_s + crate::play::tag_extra_at(base)
            };
            // The appeal is made at the touch too (`holder_act`), so like a force (`throw_race`)
            // it waits for a man who takes the throw short of the bag to get to it. Kept to
            // this option: a tag play at the same base needs no touch.
            let touch_at = if appeal {
                self.cover_reach(race.receiver, base, f64::INFINITY, BAG_TOUCH_M)
                    .0
                    + 0.05
            } else {
                f64::NEG_INFINITY
            };
            let throw_ball_at = race.ball_at.max(touch_at) + throw_tag;
            // A carry to a forced runner's bag is a force touch. To an unforced runner's bag
            // it is a tag plan: be on the bag before him and tag him as he comes in (the tag
            // itself is glove/runner contact within `tag_reach_m` in holder_act). It is
            // weighed as a tag (`out_weight`, no force continuation), never as a touch.
            // Admitted within `carry_max_m`, or from further away (e.g. 1B playing Standard
            // depth ~11.1 m off first) when carrying reaches the bag sooner than throwing to
            // the covering receiver.
            if params.carry_max_m > 0.0
                && (distance < params.carry_max_m || soonest < throw_ball_at)
            {
                let carry = |crosses| {
                    let (at, vel) = self.carry_run(by, base, crosses);
                    option(true, crosses, vel, at + carry_tag, at + carry_tag)
                };
                // With only the force to make, take the bag in stride even on an easy out.
                // For a turn or an appeal keep the plant unless crossing is clearly better.
                // A tag still needs him on the bag.
                let onto = carry(false);
                let best = if !touch {
                    onto
                } else {
                    let across = carry(true);
                    let turn = fd.pivot_wait_bag
                        || onto.continuation.iter().any(playable)
                        || across.continuation.iter().any(playable);
                    let gain = across.value > onto.value + NEAR_TIE_VALUE * onto.weight;
                    if (force && !turn) || gain {
                        across
                    } else {
                        onto
                    }
                };
                if distance < params.carry_max_m || best.ball_at < throw_ball_at {
                    options.push(best);
                }
            }
            options.push(option(
                false,
                false,
                Vec3::ZERO,
                throw_ball_at,
                race.set_ball_at.max(touch_at) + throw_tag,
            ));
        }
        options
    }

    /// When holder `by` touches base `b` if he runs there with the ball, and how he is moving
    /// then: the movement he will make ([`carry_step`]) from where he is, once he is up.
    pub(super) fn carry_run(&self, by: usize, b: u8, crosses: bool) -> (f64, Vec3) {
        let fd = &self.f[by];
        let bag = base_pos(b);
        let gap = |p: Vec3| m::hypot(bag.x - p.x, bag.y - p.y);
        let mut t = self.t.max(if fd.dove { fd.ready_at } else { fd.up_at });
        let (mut pos, mut vel) = (fd.pos, if fd.dove { Vec3::ZERO } else { fd.vel });
        while gap(pos) > BAG_TOUCH_M {
            if t > self.t + CARRY_STEP_CAP_S {
                return (t + (gap(pos) - BAG_TOUCH_M) / fd.a.speed, vel);
            }
            (pos, vel) = carry_step(pos, vel, bag, &fd.a, fd.turn_back_mps2, crosses);
            t += DT;
        }
        (t, vel)
    }
}

impl HolderOption {
    pub(super) fn evidence(self, sim: &Sim<'_>) -> choice_trace::OptionEstimate {
        choice_trace::OptionEstimate {
            runner: sim.r[self.runner].id,
            base: self.base,
            kind: if self.carry { "carry" } else { "throw" },
            force: self.force,
            runner_at: self.runner_at,
            ball_at: self.ball_at,
            direct_at: (!self.carry).then_some(self.direct_at),
            via_at: (!self.carry).then_some(self.via_at),
            set_at: Some(self.set_ball_at),
            receiver: Some(sim.f[self.receiver].id),
            receiver_at: (!self.carry).then_some(self.receiver_at),
            p_out: Some(self.p_out),
            weight: Some(self.weight),
            value: Some(self.value),
            through: self.through,
            distance: self.distance,
            second_out_p: self.continuation.map(|c| c.0),
            second_ball_at: self.continuation.map(|c| c.1),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn opt(carry: bool, value: f64, margin: f64) -> HolderOption {
        HolderOption {
            runner: 0,
            base: 1,
            carry,
            force: true,
            through: false,
            receiver: 0,
            runner_at: margin,
            ball_at: 0.0,
            set_ball_at: 0.0,
            direct_at: 0.0,
            via_at: 0.0,
            receiver_at: 0.0,
            distance: 1.0,
            p_out: value,
            weight: 1.0,
            value,
            continuation: None,
            crosses: false,
            bag_vel: Vec3::ZERO,
        }
    }
    fn best(opts: &[HolderOption]) -> Option<usize> {
        pick(opts.iter().enumerate())
    }
    // Seed 22 play 39 and seed 15 play 281: 1B one metre from the bag, carry 0.99999990 against
    // a toss to the covering pitcher 0.99999995. The sure, simpler play is the carry.
    #[test]
    fn near_certain_outs_prefer_the_carry() {
        let (carry, toss) = (opt(true, 0.9999998046582463, 0.624), opt(false, 0.9999999083800141, 0.641));
        assert_eq!(best(&[toss, carry]), Some(1));
        assert_eq!(best(&[carry, toss]), Some(0));
    }
    // Seed 0 play 230: carry 0.884 against a toss 0.898 (weight 0.89 and 0.9), a gap inside the
    // band: still the carry.
    #[test]
    fn a_toss_a_little_ahead_inside_the_band_loses_to_the_carry() {
        let (mut carry, mut toss) = (opt(true, 0.8843598, 0.285), opt(false, 0.8980838, 0.369));
        carry.weight = 0.89; toss.weight = 0.9;
        assert_eq!(best(&[toss, carry]), Some(1));
    }
    // The band is measured from the best option, not chained: a 0.985 carry is within 0.02 of the
    // 1.00 throw, but a 0.97 carry with a bigger margin is not, though it is within 0.02 of the 0.985.
    #[test]
    fn the_band_does_not_chain_from_carry_to_carry() {
        let (toss, near, far) = (opt(false, 1.00, 0.3), opt(true, 0.985, 0.4), opt(true, 0.97, 0.9));
        for order in [[toss, near, far], [far, near, toss], [near, far, toss], [toss, far, near]] {
            let i = best(&order).unwrap();
            assert_eq!(order[i].value, 0.985);
        }
    }
    // A throw ahead by more than the band (lead runner / double-play gap of 0.05) wins.
    #[test]
    fn a_throw_ahead_by_more_than_the_band_beats_the_carry() {
        let (toss, carry) = (opt(false, 1.00, 0.3), opt(true, 0.95, 0.9));
        assert_eq!(best(&[carry, toss]), Some(1));
        assert_eq!(best(&[toss, carry]), Some(0));
    }
    // The band is on the best option's scale: a carry of higher weight does not widen its own.
    // Best (weight 0.5) leads by 0.015, outside its band of 0.01; the carry's own 0.02 band
    // (weight 1.0) would have let it win.
    #[test]
    fn a_high_weight_carry_does_not_widen_its_own_band() {
        let (mut toss, mut carry) = (opt(false, 0.5, 0.3), opt(true, 0.485, 0.9));
        toss.weight = 0.5; carry.weight = 1.0;
        assert_eq!(best(&[carry, toss]), Some(1));
        assert_eq!(best(&[toss, carry]), Some(0));
    }
    #[test]
    fn a_real_difference_still_decides() {
        assert_eq!(best(&[opt(true, 0.7616, 0.169), opt(false, 0.7929, 0.185)]), Some(1));
        assert_eq!(best(&[opt(false, 0.5, 0.9), opt(true, 0.99, 0.3)]), Some(1));
    }
}
