//! The catcher's throw on a steal (agent-models §4 "Throwing on steals", §6.1 "Going on the
//! pitch"; rules-spec §8): a runner who left his base with a pitch that was not put in play
//! races the catcher's throw to the base ahead and the cover man's tag.
//!
//! One play, start to end, from the parts the rest of the sim already uses: the runner's
//! steal start and his legs (`ShuffleParams::go_at`), the catcher's exchange (Statcast), his
//! throw under drag and spin with its execution noise (`bb_physics::throw`,
//! `bb_agents::motor::execute_throw`), the cover man's run to the bag
//! (`play::run_dist`/`run_time`) and his catch-and-tag (`FielderAttrs::tag_apply_s`, his
//! `tag_reach_m`). The race decides nothing by itself: it yields the facts (`TagContact` or
//! `BaseTouched`) and the rules engine judges them.

use crate::live::bag_throw::{JUMP_CATCH_Z, OnThrow, glove_on_throw, mitt};
use crate::loose::{Chaser, PickedUp, run_down};
use crate::play::{FielderAttrs, base_pos, run_dist, run_time};

/// Base path, m (90 ft).
const BASE_L: f64 = 27.432;
use bb_math::{KeyedRng, Purpose, RngKey, Vec3, m};
use bb_physics::flight::FlightEnv;
use bb_physics::throw::{THROW_MAX_ELEV, solve_throw, throw_frame, throw_state};
use bb_rules::AgentId;

/// A grade-50 catcher's exchange on a steal, glove to release, s [S]: Statcast Catcher
/// Throwing leaderboard, 2026 stolen-base attempts, mean over 72 catchers weighted by
/// attempts 0.6425 s (`analysis/statcast/catcher_throwing.py`); the 2024 Pop Time
/// leaderboard gives 0.657 s on throws to second and third. Scaled by his `Transfer` grade
/// like any fielder's.
pub const CATCHER_EXCHANGE_50_S: f64 = 0.64;
/// σ of one catcher's exchange from throw to throw, s [E, from Statcast spreads]: one
/// attempt's pop time varies by 0.085 s (2026 attempts) and catchers' means by 0.056 s, so
/// one catcher's pop varies by about 0.064 s, of which the throw's 3% speed noise makes
/// about 0.038 s; the rest, 0.05 s, is his exchange.
pub const CATCHER_EXCHANGE_SIGMA_S: f64 = 0.05;
/// Height at the bag the catcher aims his throw, m [E]: knee-high on the bag, where the tag
/// goes down on a sliding runner.
pub const STEAL_THROW_Z: f64 = 0.5;
/// Height at first base the catcher aims on an uncaught third strike force play, m [E].
pub const FIRST_BASE_THROW_Z: f64 = 1.1;
/// Batter reaction delay after swinging over a bounced third strike before breaking for first, s [E].
pub const UNCAUGHT_STRIKE_REACT_S: f64 = 0.28;
/// A throw arriving farther than this to the side of the bag gets past the cover man, m [E]:
/// his receiving reach (`live::RECEIVE_REACH`, 1.5 m) and the half a step he can take while he
/// stays ready to put the tag down. The runner is then safe, and may go on ([`crate::loose`]).
pub const STEAL_WILD_M: f64 = 2.1;
/// A throw he does not hold but keeps in front of him costs him this long to pick up, s [E].
const KNOCKED_DOWN_S: f64 = 0.9;
/// The runner is safe once his leading foot is this close to the bag, m: the live play's
/// `ON_BAG_TAG_M`, the same rule a tag at a base uses there.
pub const ON_BAG_M: f64 = 0.3;
/// How much later a sliding runner touches the bag than one running through it, s [S]:
/// Ficklin, Dapena & Brunfeldt (2016, J Sport Health Sci 5:356, PMC6188574), nine Division I
/// players stealing second from a 13 ft lead over 22.9 m: run through (toe past the front of
/// the base) 3.28 s, head-first slide (first contact) 3.33 s, feet-first 3.40 s. Head-first
/// first, then feet-first.
pub const SLIDE_EXTRA_S: [f64; 2] = [0.05, 0.12];
/// The cover man's catch-to-tag on a steal is the time to bring the ball in his glove from
/// where he caught it down to the runner's tag point: a floor plus a sweep time for each metre
/// of glove travel. Lund, Ficklin & Reilly-Boccia, "Temporal description of the stolen base
/// in high school softball" (The Sport Journal; 300 Hz video, six throw regions, one-way
/// ANOVA F(5,95) = 17.5): received to ball-in-glove on the ground at the base's runner side,
/// 0.21 s for throws below the waist on the runner's side, 0.40 s for throws above the waist,
/// 0.45 s in the dirt, 0.50 s on the far side; 0.33 s on average. Above the waist against
/// below is about 0.85 m more glove travel for 0.19 s more: [`TAG_SWEEP_S_PER_M`] 0.22 s/m.
/// The ideal throw still moves the glove about 0.25 m, so the floor is 0.21 − 0.25 × 0.22 ≈
/// 0.155 s for that study's players. [S, one study, young players]
pub const TAG_SWEEP_S_PER_M: f64 = 0.22;
/// The floor of the catch-to-tag above, for a fielder whose `tag_apply_s` is the typical
/// [`TYPICAL_TAG_APPLY_S`]; a fielder's own floor scales with his `tag_apply_s`. [S] (see
/// [`TAG_SWEEP_S_PER_M`])
pub const TAG_FLOOR_S: f64 = 0.155;
/// The same at second or third on a steal. The man there is quicker than those softball
/// players: from the catch to the touch of the runner Suzuki et al. (2019,
/// doi:10.5432/jjpehss.18035) measured 0.164 ± 0.116 s in 178 steals of second in baseball,
/// everything included. Fitted so that 1 runner in 5 is caught, as in MLB, with catchers' throws
/// that miss high and low too.
pub const STEAL_TAG_FLOOR_S: f64 = 0.105;
/// The typical fielder's `tag_apply_s` (`FielderAttrs::average`), s.
pub const TYPICAL_TAG_APPLY_S: f64 = 0.25;
/// A throw that hits the ground before the bag must be picked off the hop before the tag:
/// the softball study's throws in the dirt took 0.45 s against 0.21 s for the ideal ones,
/// 0.24 s more. [S]
pub const TAG_DIRT_EXTRA_S: f64 = 0.24;

/// Everything the race needs, as it stands when the catcher has the ball.
pub struct StealInput<'a> {
    pub env: &'a FlightEnv,
    pub seed: u64,
    pub play: u32,
    pub catcher: AgentId,
    pub catcher_attrs: FielderAttrs,
    pub catcher_pos: Vec3,
    /// The man who covers the base ahead, and where he stands before the pitch.
    pub cover: AgentId,
    pub cover_attrs: FielderAttrs,
    pub cover_pos: Vec3,
    pub runner: AgentId,
    /// The base he left (1 or 2).
    pub from: u8,
    /// His primary lead, as base-path coordinate from home, m.
    pub primary_s: f64,
    pub v_max: f64,
    pub tau: f64,
    pub shuffle: bb_agents::running::ShuffleParams,
    /// When the catcher has the pitch in his glove, s from the release.
    pub t_catch: f64,
    /// When the cover man breaks in response to the runner or the missed pitch, s.
    pub t_cover_go: f64,
    /// The other fielders, who can run down a throw that gets away.
    pub others: &'a [Chaser],
}

/// How the race came out, with what a viewer and the lab need.
#[derive(Clone, Debug, PartialEq)]
pub struct StealRace {
    pub runner: AgentId,
    pub from: u8,
    pub safe: bool,
    /// When his foot reaches the bag (he is safe from then on), s.
    pub t_touch: f64,
    pub t_break: f64,
    pub head_first: bool,
    pub out_of_play: bool,
    /// The throw got away in play: who picked it up.
    pub loose: Option<PickedUp>,
    /// When the cover man can first put the tag down at the bag, s (∞: the throw got by).
    pub t_tag: f64,
    pub exchange_s: f64,
    pub t_release: f64,
    pub release_speed: f64,
    /// When the cover man has the ball, and where, s and m.
    pub t_receive: f64,
    pub receive_at: Vec3,
    /// How far from the bag the throw arrived, m (horizontal).
    pub off_m: f64,
    /// When the cover man reaches the bag, s.
    pub t_cover_bag: f64,
    /// Statcast's pop time: catcher's catch to the cover man's catch, s.
    pub pop_s: f64,
    /// Statcast's runner distance from the base ahead as the catcher catches the pitch, ft.
    pub dist_at_catch_ft: f64,
    /// Ground he gained past his primary lead by the catch, ft.
    pub gain_at_catch_ft: f64,
    /// The thrown ball, every 0.01 s from the release to the catch: (t, position).
    pub ball: Vec<(f64, Vec3)>,
    /// The cover man's run: (t, position).
    pub cover_track: Vec<(f64, Vec3)>,
}

impl StealRace {
    /// The rules facts the race yields: the runner's touch, or the tag before it.
    pub fn facts(&self, fielder: AgentId) -> Vec<bb_rules::Input> {
        if self.safe {
            vec![bb_rules::Input::BaseTouched { t: self.t_touch, agent: self.runner, base: self.from + 1, holding_ball: false }]
        } else {
            vec![bb_rules::Input::TagContact { t: self.t_tag, fielder, runner: self.runner, holding_ball: true }]
        }
    }
}

/// The runner's path coordinate at `t` (s from the release), going with the pitch.
fn runner_s(inp: &StealInput, t: f64) -> f64 {
    inp.primary_s + inp.shuffle.go_at(t, inp.v_max, inp.tau).0
}

pub(crate) fn touch_time(from: u8, primary: f64, sh: &bb_agents::running::ShuffleParams, speed: f64, tau: f64, head: bool) -> f64 {
    let goal = (from + 1) as f64 * BASE_L - ON_BAG_M;
    let (mut lo, mut hi) = (sh.steal_go_s, sh.steal_go_s + 20.0);
    for _ in 0..48 {
        let mid = 0.5 * (lo + hi);
        if primary + sh.go_at(mid, speed, tau).0 >= goal { hi = mid } else { lo = mid }
    }
    hi + SLIDE_EXTRA_S[if head { 0 } else { 1 }]
}

/// The track of a man who steals, to the base and on: `past` is how far a head-first slide goes
/// past it (agent-models §6.2, "Past the base").
pub(crate) fn slide_track(
    c: &crate::running::Contest,
    primary: f64,
    sh: &bb_agents::running::ShuffleParams,
    speed: f64,
    tau: f64,
    past: f64,
) -> Vec<(f64, Vec3)> {
    let from = c.base - 1;
    let slide = c.t_touch - 0.45;
    let end = c.t_touch.min(c.t_tag);
    let mut path = crate::live::shuffle_track(from, primary, sh, bb_agents::running::OnThePitch::Go, speed, tau, end.min(slide));
    if end > slide {
        let start = path.last().unwrap().1;
        path.push((end, start + (base_pos(c.base) - start) * ((end - slide) / 0.45)));
    }
    let (stop, at) = *path.last().unwrap();
    let along = (base_pos(c.base) - base_pos(from)).normalized();
    if c.head_first && c.t_touch <= c.t_tag && past > 0.0 {
        // He slides on past the base, and comes back to it as he gets up.
        use crate::live::past_base::{slid_on_m, still_past};
        let v = (at - path[path.len() - 2].1).norm() / 0.45;
        path.extend((1..=22).map(|i| 0.1 * i as f64).map(|s| {
            (
                stop + s,
                at + along * (slid_on_m(s, v, past) * still_past(s)),
            )
        }));
    } else {
        path.push((stop + 0.6, at));
    }
    path
}

/// The chance the catcher sees that the man on third comes home on his throw to second
/// [E, fitted to how seldom big-league catchers get the other runner].
pub const HOME_ON_THROW: f64 = 0.8;

/// Whether the catcher throws to second when a man is on third (agent-models §4). `late_s` is
/// how much later than the tag he expects the runner. The out must be worth more to him than
/// the danger that the man on third scores on the throw.
pub fn throws_with_third_taken(late_s: f64, outs: u8) -> bool {
    use bb_agents::running::{AdvanceParams, phi, run_expectancy as runs};
    let p_out = phi(late_s / AdvanceParams::default().sigma_race_s);
    let saved = runs(0b110, outs) - runs(0b100, outs + 1);
    let lost = 1.0 + runs(0b010, outs) - runs(0b110, outs);
    p_out * saved > (1.0 - p_out) * HOME_ON_THROW * lost
}

/// Run the race (agent-models §4, §6.1; rules-spec §8).
pub fn race(inp: &StealInput) -> StealRace {
    race_on_pitch(inp, 0.0, &Default::default())
}

/// Recovery to throwing posture [E]. Reach outside the receiving pocket
/// costs hand travel at the glove model's 6 m/s. A block also costs a rise.
pub fn recovery_s(p: Vec3, dirt: bool) -> f64 {
    let outside = (p.x.abs() - 0.35).max(0.0);
    let vertical = (p.z - 1.15).max(0.45 - p.z).max(0.0);
    m::hypot(outside, vertical) / 6.0 + if dirt { 0.32 } else { 0.0 }
}

pub(crate) fn race_on_pitch(inp: &StealInput, recovery: f64, field: &bb_physics::ground::Field) -> StealRace {
    let bag = base_pos(inp.from + 1);
    // Choose the quicker head-first reach when the race looks close.
    let feet = touch_time(inp.from, inp.primary_s, &inp.shuffle, inp.v_max, inp.tau, false);
    let head_first = feet > inp.t_catch + CATCHER_EXCHANGE_50_S + (bag - inp.catcher_pos).norm() / inp.catcher_attrs.arm + 0.36;
    let t_touch = if head_first { feet + SLIDE_EXTRA_S[0] - SLIDE_EXTRA_S[1] } else { feet };
    let dist_at_catch_ft = ((inp.from + 1) as f64 * BASE_L - runner_s(inp, inp.t_catch)) / 0.3048;

    // The catcher: his exchange, then a full-effort throw at the bag, knee-high.
    let mut r = KeyedRng::new(RngKey { game_seed: inp.seed, play_index: inp.play, agent_id: inp.catcher, purpose: Purpose::ThrowExecution, sub_index: 0 });
    let scale = inp.catcher_attrs.transfer / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S;
    let exchange_s = recovery + (CATCHER_EXCHANGE_50_S * scale + CATCHER_EXCHANGE_SIGMA_S * r.truncated_normal(bb_agents::motor::TRUNC_SIGMA)).max(0.3);
    let t_release = inp.t_catch + exchange_s;
    let flight = base_throw(
        &BaseThrow {
            env: inp.env,
            field,
            origin: inp.catcher_pos,
            thrower: inp.catcher_attrs,
            release_z: inp.catcher_attrs.release_z(1, false),
            bag,
            approach: base_pos(inp.from),
            cover: Chaser {
                id: inp.cover,
                spot: inp.cover_pos,
                from: inp.t_cover_go,
                attrs: inp.cover_attrs,
            },
            others: inp.others,
            t_release,
            aim_z: STEAL_THROW_Z,
            tag_floor_s: Some(STEAL_TAG_FLOOR_S),
        },
        &mut r,
    );
    let TagThrow { t_receive, t_tag, at_bag, off_m, t_cover_bag, ball, cover_track, speed, .. } = flight;
    // Even with the glove down early the runner must enter reach.
    let t_tag = t_tag.max(t_touch - inp.cover_attrs.throw_choice.tag_reach_m / inp.v_max);
    let safe = t_touch <= t_tag;
    StealRace {
        runner: inp.runner,
        from: inp.from,
        safe,
        t_touch,
        t_break: inp.shuffle.steal_go_s,
        head_first,
        out_of_play: flight.out_of_play,
        loose: flight.loose,
        t_tag,
        exchange_s,
        t_release,
        release_speed: speed,
        t_receive,
        receive_at: at_bag,
        off_m,
        t_cover_bag,
        pop_s: t_receive - inp.t_catch,
        dist_at_catch_ft,
        gain_at_catch_ft: (runner_s(inp, inp.t_catch) - inp.primary_s) / 0.3048,
        ball,
        cover_track,
    }
}

/// A throw to tag a runner, shared by the pitcher and catcher.
pub(crate) struct TagThrow {
    pub t_receive: f64,
    pub t_tag: f64,
    pub at_bag: Vec3,
    pub off_m: f64,
    pub t_cover_bag: f64,
    pub ball: Vec<(f64, Vec3)>,
    pub cover_track: Vec<(f64, Vec3)>,
    pub speed: f64,
    pub clean_tag: f64,
    pub out_of_play: bool,
    /// It got away in play: who picked it up.
    pub loose: Option<PickedUp>,
}

/// A throw from a standing start to a man at a base.
pub(crate) struct BaseThrow<'a> {
    pub env: &'a FlightEnv,
    pub field: &'a bb_physics::ground::Field,
    pub origin: Vec3,
    pub thrower: FielderAttrs,
    pub release_z: f64,
    pub bag: Vec3,
    /// Where the runner comes from.
    pub approach: Vec3,
    /// The man who takes it: he breaks for the bag at `from`.
    pub cover: Chaser,
    pub others: &'a [Chaser],
    pub t_release: f64,
    pub aim_z: f64,
    /// The floor of his catch-to-tag, s; none when touching the bag is enough.
    pub tag_floor_s: Option<f64>,
}

/// The same run to the bag supplies the throw race, replay and live state at contact.
#[derive(Clone, Copy, Debug)]
pub struct CoverRun {
    pub index: usize,
    pub base: u8,
    pub go: f64,
}

impl CoverRun {
    pub(crate) fn motion(self, spot: Vec3, a: FielderAttrs, end: f64) -> (Vec<(f64, Vec3)>, Vec3) {
        cover_motion(spot, base_pos(self.base), a, self.go, end)
    }
}

fn cover_motion(spot: Vec3, bag: Vec3, a: FielderAttrs, go: f64, end: f64) -> (Vec<(f64, Vec3)>, Vec3) {
    let delta = Vec3::new(bag.x - spot.x, bag.y - spot.y, 0.0);
    let arrival = go + run_time(delta.norm(), a.speed, a.tau_a);
    let stop = end.min(arrival);
    let mut track = vec![(go, spot)];
    if stop <= go { return (track, Vec3::ZERO); }
    let dir = delta.normalized();
    let pos = |t| spot + dir * run_dist(t - go, a.speed, a.tau_a);
    let mut t = go + 0.05;
    while t < stop - 1e-9 && track.len() < crate::live::MAX_TRACK_SAMPLES {
        track.push((t, pos(t)));
        t += 0.05;
    }
    if stop == arrival {
        track.push((arrival, spot + delta));
        (track, Vec3::ZERO)
    } else {
        track.push((stop, pos(stop)));
        (track, dir * (a.speed * (1.0 - m::exp(-(stop - go) / a.tau_a))))
    }
}

pub(crate) fn base_throw(inp: &BaseThrow, r: &mut KeyedRng) -> TagThrow {
    let &BaseThrow {
        env,
        thrower,
        bag,
        aim_z,
        t_release,
        ..
    } = inp;
    let Chaser {
        id,
        spot,
        from: go,
        attrs: cover,
    } = inp.cover;
    let tgt = Vec3::new(bag.x, bag.y, aim_z);
    let r0 = crate::live::throw_release_point(inp.origin, tgt, thrower.throws, inp.release_z);
    let d = m::hypot(tgt.x - r0.x, tgt.y - r0.y);
    let v_aim = thrower.arm;
    let elev = solve_throw(&throw_frame(env, tgt - r0), r0.z, aim_z, d, v_aim)
        .map(|s| s.elev)
        .unwrap_or(THROW_MAX_ELEV);
    let ex = bb_agents::motor::execute_throw(
        v_aim,
        &bb_agents::motor::ThrowNoise::new(thrower.arm_sigma).with_slip(thrower.slip),
        r,
    );
    let h = Vec3::new(tgt.x - r0.x, tgt.y - r0.y, 0.0)
        .normalized()
        .rotate(Vec3::Z, ex.yaw_err);
    let launch = throw_state(r0, h, ex.speed, elev + ex.pitch_err);
    // The whole way of the ball, with its bounces, as if nobody touched it.
    let path =
        bb_physics::ground::batted_path(env, inp.field, launch, t_release, |_, _| (0.0, 0.0));
    // Where it passes the bag: its nearest point to the bag over the ground.
    let mut best = (f64::INFINITY, t_release, r0);
    let mut ball = Vec::new();
    let mut t = t_release;
    let t_end = path.t_end();
    while t <= t_end + 1e-9 && ball.len() < crate::live::MAX_TRACK_SAMPLES {
        let (p, _) = path.at(t.min(t_end));
        ball.push((t.min(t_end), p));
        let dh = m::hypot(p.x - bag.x, p.y - bag.y);
        if dh < best.0 {
            best = (dh, t.min(t_end), p);
        } else if dh > best.0 + 0.5 {
            break;
        }
        t += 0.005;
    }
    let (off_m, t_ball, at_bag) = best;
    ball.retain(|k| k.0 <= t_ball + 1e-9);
    if ball.len() < 2 {
        ball.push((t_release + 0.005, path.at(t_release + 0.005).0));
    }
    let landed = path.first_bounce().map(|b| b.0).filter(|&t| t < t_ball);

    let ca = &cover;
    let d_cover = m::hypot(bag.x - spot.x, bag.y - spot.y);
    let (mut cover_track, _) = cover_motion(spot, bag, cover, go, f64::INFINITY);
    let t_cover_bag = cover_track.last().unwrap().0;

    // His catch, then the tag at the bag's front edge toward the runner: `tag_apply_s` for a
    // ball within his tag reach of it, and a step for the rest.
    // A late cover cannot catch a ball which has already gone by.
    let remaining = (d_cover - run_dist((t_ball - go).max(0.0), ca.speed, ca.tau_a)).max(0.0);
    let beyond =
        off_m > STEAL_WILD_M || remaining > ca.throw_choice.tag_reach_m || at_bag.z > JUMP_CATCH_Z;
    let take = if beyond {
        OnThrow::Past
    } else {
        glove_on_throw(
            ca.hands * mitt(id),
            t_ball - landed.unwrap_or(t_release),
            off_m,
            r,
        )
    };
    let wild = take == OnThrow::Past;
    let (mut out_of_play, mut loose) = (false, None);
    if wild {
        // He sees it go by and turns after it, from where he got to. The others were on their
        // way as the throw left the hand.
        let dir = (bag - spot).normalized();
        let turned = t_ball + ca.reaction;
        let here = spot + dir * run_dist((turned - go).max(0.0), ca.speed, ca.tau_a).min(d_cover);
        let mut men = vec![Chaser {
            id,
            spot: here,
            from: turned,
            attrs: cover,
        }];
        men.extend(inp.others.iter().map(|c| Chaser {
            from: c.from.max(t_release + c.attrs.reaction),
            ..*c
        }));
        loose = run_down(&path, t_ball, &men);
        out_of_play = loose.is_none();
        let until = loose.as_ref().map_or(t_end, |l| l.t);
        let mut t = t_ball;
        while t < until - 1e-9 && ball.len() < crate::live::MAX_TRACK_SAMPLES {
            t = (t + 0.02).min(until);
            ball.push((t, path.at(t.min(t_end)).0));
        }
        cover_track.retain(|k| k.0 < turned);
        cover_track.push((turned, here));
        if let Some(l) = loose.as_ref().filter(|l| l.by == id) {
            cover_track.extend(l.track.iter().skip(1));
        }
    }
    let t_receive = t_ball;
    let toward_runner = (inp.approach - bag).normalized();
    let tag_pt = Vec3::new(bag.x, bag.y, 0.1) + toward_runner * 0.2;
    // To the side he must step for what is past his reach; up or down only his glove goes.
    let reach = ca.throw_choice.tag_reach_m;
    let aside = m::hypot(at_bag.x - tag_pt.x, at_bag.y - tag_pt.y);
    let step = (aside - reach).max(0.0);
    let glove = m::hypot(aside.min(reach), at_bag.z - tag_pt.z);
    // The glove's sweep from the catch to the tag point (within his reach), a pick of a
    // throw that hit the ground short of the bag, and a step for a ball beyond his reach.
    let tag_s = if let Some(floor) = inp.tag_floor_s {
        floor * ca.tag_apply_s / TYPICAL_TAG_APPLY_S
            + TAG_SWEEP_S_PER_M * glove
            + if landed.is_some() {
                TAG_DIRT_EXTRA_S
            } else {
                0.0
            }
            + if step > 0.0 {
                run_time(step, ca.speed, ca.tau_a)
            } else {
                0.0
            }
    } else {
        0.0
    };
    let t_tag = if wild {
        f64::INFINITY
    } else {
        t_receive.max(t_cover_bag)
            + tag_s
            + if take == OnThrow::Dropped {
                KNOCKED_DOWN_S
            } else {
                0.0
            }
    };
    let clean_tag = t_receive.max(t_cover_bag)
        + if let Some(floor) = inp.tag_floor_s {
            floor * ca.tag_apply_s / TYPICAL_TAG_APPLY_S + TAG_SWEEP_S_PER_M * (tgt - tag_pt).norm()
        } else {
            0.0
        };
    TagThrow {
        t_receive,
        t_tag,
        at_bag,
        off_m,
        t_cover_bag,
        ball,
        cover_track,
        speed: ex.speed,
        clean_tag,
        out_of_play,
        loose,
    }
}

/// Race between the batter running to first and the catcher throwing after a bounced third strike.
pub(crate) struct UncaughtStrikeInput<'a> {
    pub env: &'a FlightEnv,
    pub field: &'a bb_physics::ground::Field,
    pub seed: u64,
    pub play: u32,
    pub catcher: AgentId,
    pub catcher_attrs: FielderAttrs,
    pub catcher_pos: Vec3,
    pub first: AgentId,
    pub first_attrs: FielderAttrs,
    pub first_pos: Vec3,
    /// The other fielders, who can run down a throw that gets away.
    pub others: &'a [Chaser],
    pub batter_box: Vec3,
    pub v_max: f64,
    pub tau: f64,
    /// From the ball in his hand until he can throw, s.
    pub recovery_s: f64,
    pub t_plate: f64,
    /// When the catcher has the ball.
    pub t_ball: f64,
    /// He keeps the ball when the batter is far ahead of it.
    pub may_hold: bool,
}

pub(crate) struct UncaughtStrikeRace {
    pub safe: bool,
    pub t_touch: f64,
    pub t_go: f64,
    pub t_out: f64,
    pub exchange_s: f64,
    pub t_release: f64,
    pub t_receive: f64,
    /// When a clean catch at the bag would have put him out.
    pub clean_out: f64,
    pub loose: Option<PickedUp>,
    pub out_of_play: bool,
    /// He did not throw.
    pub held: bool,
    pub ball: Vec<(f64, Vec3)>,
    pub cover_track: Vec<(f64, Vec3)>,
    pub batter_track: Vec<(f64, Vec3)>,
}

pub(crate) fn uncaught_third_race(inp: &UncaughtStrikeInput<'_>) -> UncaughtStrikeRace {
    let bag = base_pos(1);
    let t_go = inp.t_plate + UNCAUGHT_STRIKE_REACT_S;
    let d_run = m::hypot(bag.x - inp.batter_box.x, bag.y - inp.batter_box.y);
    let t_touch = t_go + bb_agents::running::accel_time(d_run, 0.0, inp.v_max, inp.tau);

    let mut r = KeyedRng::new(RngKey {
        game_seed: inp.seed,
        play_index: inp.play,
        agent_id: inp.catcher,
        purpose: Purpose::ThrowExecution,
        sub_index: 1,
    });
    let scale = inp.catcher_attrs.transfer / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S;
    let exchange_s = inp.recovery_s
        + (CATCHER_EXCHANGE_50_S * scale
            + CATCHER_EXCHANGE_SIGMA_S * r.truncated_normal(bb_agents::motor::TRUNC_SIGMA))
        .max(0.3);
    let t_cover_go = inp.t_plate + crate::play::IF_REACTION_S;
    let d_cover = m::hypot(bag.x - inp.first_pos.x, bag.y - inp.first_pos.y);
    let t_cover_bag = t_cover_go + run_time(d_cover, inp.first_attrs.speed, inp.first_attrs.tau_a);
    // Let the catcher wait briefly so the throw arrives as the first baseman reaches the bag
    // rather than sailing past him, but never past the moment needed to beat the batter.
    let d_throw = m::hypot(bag.x - inp.catcher_pos.x, bag.y - inp.catcher_pos.y);
    let est_flight_s = d_throw / (0.9 * inp.catcher_attrs.arm);
    let wait_until = (t_cover_bag - est_flight_s).min(t_touch - est_flight_s);
    let t_release = (inp.t_ball + exchange_s).max(wait_until);
    let held = inp.may_hold
        && inp.t_ball + exchange_s + est_flight_s > t_touch + crate::loose_pitch::FAR_AHEAD_S;
    let flight = base_throw(
        &BaseThrow {
            env: inp.env,
            field: inp.field,
            origin: inp.catcher_pos,
            thrower: inp.catcher_attrs,
            release_z: inp.catcher_attrs.release_z(1, false),
            bag,
            approach: inp.batter_box,
            cover: Chaser {
                id: inp.first,
                spot: inp.first_pos,
                from: t_cover_go,
                attrs: inp.first_attrs,
            },
            others: inp.others,
            t_release,
            aim_z: FIRST_BASE_THROW_Z,
            tag_floor_s: None,
        },
        &mut r,
    );
    let flight = if held {
        let (cover_track, _) = cover_motion(
            inp.first_pos,
            bag,
            inp.first_attrs,
            t_cover_go,
            f64::INFINITY,
        );
        TagThrow {
            t_tag: f64::INFINITY,
            out_of_play: false,
            ball: vec![],
            cover_track,
            ..flight
        }
    } else {
        flight
    };
    let t_out = flight.t_tag;
    let safe = t_touch <= t_out;
    let end = t_touch.min(t_out).min(
        flight
            .ball
            .last()
            .map_or(t_touch, |k| k.0)
            .max(t_touch.min(t_out)),
    ) + 0.5;
    let dir = Vec3::new(bag.x - inp.batter_box.x, bag.y - inp.batter_box.y, 0.0).normalized();
    let mut batter_track = vec![(0.0, inp.batter_box), (t_go, inp.batter_box)];
    let mut t = t_go + 0.05;
    while t < end - 1e-9 && batter_track.len() < crate::live::MAX_TRACK_SAMPLES {
        let dist = bb_agents::running::accel_dist(t - t_go, 0.0, inp.v_max, inp.tau).min(d_run);
        batter_track.push((t, inp.batter_box + dir * dist));
        t += 0.05;
    }
    let final_dist =
        bb_agents::running::accel_dist((end - t_go).max(0.0), 0.0, inp.v_max, inp.tau).min(d_run);
    batter_track.push((end, inp.batter_box + dir * final_dist));
    UncaughtStrikeRace {
        safe,
        t_touch,
        t_go,
        t_out,
        exchange_s,
        t_release,
        t_receive: flight.t_receive,
        clean_out: flight.clean_tag,
        loose: flight.loose,
        out_of_play: flight.out_of_play,
        held,
        ball: flight.ball,
        cover_track: flight.cover_track,
        batter_track,
    }
}

/// Who covers second on a steal [C, convention]: the second baseman with a right-handed batter
/// up, the shortstop with a left-handed one (the man on the batter's pull side stays home).
/// Zero-based position index (2B 3, SS 5).
pub fn second_base_cover(bats: bb_observe::Hand) -> usize {
    match bats {
        bb_observe::Hand::Right => 3,
        bb_observe::Hand::Left => 5,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(env: &FlightEnv, seed: u64, play: u32, bats: bb_observe::Hand, v_max: f64) -> StealInput<'_> {
        let home = crate::play::home_positions_for(bats, true, false, 0);
        let c = second_base_cover(bats);
        let sh = bb_agents::running::ShuffleParams::default();
        StealInput {
            env,
            seed,
            play,
            catcher: 0x0182,
            catcher_attrs: FielderAttrs::average(1),
            catcher_pos: home[1],
            cover: 0x0181 + c as u16,
            cover_attrs: FielderAttrs::average(c),
            cover_pos: home[c],
            runner: 0x0003,
            from: 1,
            primary_s: crate::live::primary_s(1, bb_agents::running::LeadSize::Normal),
            v_max,
            tau: bb_agents::running::LEAGUE_TAU_S,
            shuffle: sh,
            t_catch: 0.43,
            // As the game sends him: on the runner's break, at the latest on the catch.
            t_cover_go: (sh.steal_go_s + 0.55).min(0.43) + crate::play::IF_REACTION_S,
            others: &[],
        }
    }

    #[test]
    fn the_catcher_keeps_the_ball_when_the_man_on_third_is_worth_more() {
        for outs in 0..3 {
            assert!(
                throws_with_third_taken(0.3, outs),
                "an easy out, {outs} out"
            );
            assert!(
                !throws_with_third_taken(-0.5, outs),
                "no chance, {outs} out"
            );
        }
        // With two out the run counts for more against the out.
        let least = |outs| {
            (-100..100)
                .map(|i| i as f64 * 0.01)
                .find(|&l| throws_with_third_taken(l, outs))
                .unwrap()
        };
        assert!(least(2) > least(0));
    }

    #[test]
    fn late_cover_must_reach_the_missed_throw_to_stop_it() {
        let env = FlightEnv::default_env();
        let mut i = input(&env, 7, 0, bb_observe::Hand::Right, 8.5);
        i.cover_attrs.speed = 2.0;
        let r = race(&i);
        assert!(r.t_tag.is_infinite() && !r.out_of_play);
        let &(end, ball) = r.ball.last().unwrap();
        let &(at, fielder) = r.cover_track.last().unwrap();
        assert!(end > r.t_receive + i.cover_attrs.reaction);
        assert_eq!(end, at);
        assert!((ball - fielder).norm() <= i.cover_attrs.throw_choice.tag_reach_m);
        for w in r.cover_track.windows(2) {
            let dt = w[1].0 - w[0].0;
            assert!(dt > 0.0 && (w[1].1 - w[0].1).norm() <= i.cover_attrs.speed * dt + 1e-8);
        }
    }

    #[test]
    fn a_wild_throw_is_run_down_by_the_man_who_gets_there_first() {
        let env = FlightEnv::default_env();
        let home = crate::play::home_positions_for(bb_observe::Hand::Right, true, false, 0);
        let others: Vec<Chaser> = (0..9)
            .filter(|&k| k != 3)
            .map(|k| Chaser {
                id: 0x0181 + k as u16,
                spot: home[k],
                from: 0.43,
                attrs: FielderAttrs::average(k),
            })
            .collect();
        let mut by = Vec::new();
        for play in 0..60 {
            let mut i = input(&env, 7, play, bb_observe::Hand::Right, 8.5);
            i.catcher_attrs.arm_sigma = 0.1;
            i.others = &others;
            let r = race(&i);
            assert_eq!(r.loose.is_some(), r.t_tag.is_infinite() && !r.out_of_play);
            let Some(l) = &r.loose else { continue };
            // The ball stops in his hand, and he ran there no faster than he can.
            let &(t, ball) = r.ball.last().unwrap();
            let &(at, man) = l.track.last().unwrap();
            assert!((t - l.t).abs() < 1e-9 && at <= t + 1e-9 && l.t > r.t_receive);
            assert!(m::hypot(ball.x - man.x, ball.y - man.y) < 1.0);
            for w in l.track.windows(2) {
                assert!((w[1].1 - w[0].1).norm() <= 9.5 * (w[1].0 - w[0].0) + 1e-6);
            }
            by.push(l.by);
        }
        // Mostly the center fielder, behind second; now and then an infielder near the ball.
        let center = by.iter().filter(|&&b| b == 0x0188).count();
        assert!(by.len() > 10 && 2 * center > by.len(), "{by:x?}");
    }

    #[test]
    fn high_wide_and_blocked_pitches_cost_exchange_time() {
        let env = FlightEnv::default_env();
        let i = input(&env, 7, 2, bb_observe::Hand::Right, 8.5);
        let clean = race(&i);
        for (x,z,dirt) in [(0.0,1.8,false), (0.8,0.7,false), (0.0,0.1,true)] {
            let cost = recovery_s(Vec3::new(x,0.0,z),dirt);
            let r = race_on_pitch(&i, cost, &Default::default());
            assert!(cost > 0.0 && (r.exchange_s - clean.exchange_s - cost).abs() < 1e-8);
            assert_eq!(r.t_touch, clean.t_touch);
        }
    }

    // The catcher's parts are Statcast's: exchange 0.64 s, flight about 1.27 s at about 80
    // mph, pop about 1.91 s (2026 attempts).
    #[test]
    fn the_catchers_pop_time_is_statcasts() {
        let env = FlightEnv::default_env();
        let n = 400;
        let (mut pop, mut exch, mut flight, mut speed) = (0.0, 0.0, 0.0, 0.0);
        for play in 0..n {
            let r = race(&input(&env, 7, play, bb_observe::Hand::Right, 8.69));
            pop += r.pop_s;
            exch += r.exchange_s;
            flight += r.pop_s - r.exchange_s;
            speed += r.release_speed;
        }
        let k = n as f64;
        let (pop, exch, flight, mph) = (pop / k, exch / k, flight / k, bb_math::units::mps_to_mph(speed / k));
        eprintln!("pop {pop:.3} exchange {exch:.3} flight {flight:.3} release {mph:.1} mph");
        assert!((exch - 0.6425).abs() < 0.01, "exchange {exch:.3}");
        assert!((mph - 79.7).abs() < 0.5, "release {mph:.1} mph");
        assert!((flight - 1.2655).abs() < 0.08, "flight {flight:.3}");
        assert!((pop - 1.908).abs() < 0.08, "pop {pop:.3}");
    }

    // The catch-to-tag spreads with where the throw arrives (Lund, Ficklin & Reilly-Boccia):
    // a throw near the tag point is tagged in about the 0.16 s Suzuki et al. (2019) measured in
    // baseball, a high or wide one later, and the spread is about their 0.12 s.
    #[test]
    fn the_tag_takes_longer_the_farther_the_glove_must_travel() {
        let env = FlightEnv::default_env();
        let (mut near, mut far, mut all) = (Vec::new(), Vec::new(), Vec::new());
        for play in 0..600 {
            let r = race(&input(&env, 7, play, bb_observe::Hand::Right, 8.69));
            if !r.t_tag.is_finite() { continue; }
            // Off the ground he takes longer, and may not hold it at once.
            if r.ball.iter().any(|b| b.1.z < 0.05) {
                continue;
            }
            let tag = r.t_tag - r.t_receive;
            let bag = base_pos(2);
            let tag_pt = Vec3::new(bag.x, bag.y, 0.1) + (base_pos(1) - bag).normalized() * 0.2;
            let d = (r.receive_at - tag_pt).norm();
            if d < 0.4 && r.receive_at.z > 0.05 { near.push(tag) } else if d > 1.0 { far.push(tag) }
            all.push(tag);
        }
        let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
        let sd = {
            let m = mean(&all);
            (all.iter().map(|x| (x - m).powi(2)).sum::<f64>() / all.len() as f64).sqrt()
        };
        eprintln!(
            "near {:.3} ({}), far {:.3} ({}), all {:.3} sd {sd:.3}",
            mean(&near),
            near.len(),
            mean(&far),
            far.len(),
            mean(&all)
        );
        assert!(
            !near.is_empty() && (mean(&near) - 0.164).abs() < 0.03,
            "near {:.3}",
            mean(&near)
        );
        assert!(mean(&far) > mean(&near) + 0.15);
        assert!(sd > 0.10 && sd < 0.25, "sd {sd:.3}");
    }

    // A base stealer of Statcast's speed is where Statcast's are when the catcher catches, and
    // the cover man is at the bag before the ball.
    #[test]
    fn the_runner_and_the_cover_man_are_where_they_should_be() {
        let env = FlightEnv::default_env();
        for bats in [bb_observe::Hand::Right, bb_observe::Hand::Left] {
            let r = race(&input(&env, 7, 1, bats, 28.5 * 0.3048));
            assert!((r.dist_at_catch_ft - 56.6).abs() < 1.5, "{:.1} ft at the catch", r.dist_at_catch_ft);
            assert!(r.t_cover_bag < r.t_receive + 1e-9 && r.t_cover_bag < r.t_release + 1.2, "cover at {:.2}, ball at {:.2}", r.t_cover_bag, r.t_receive);
            assert!(r.t_touch > r.t_release && r.t_touch < 0.43 + 2.5, "touch at {:.2}", r.t_touch);
        }
    }

    #[test]
    fn uncaught_third_race_handles_clean_out_and_wild_throw_to_first() {
        let env = FlightEnv::default_env();
        let home = crate::play::home_positions_for(bb_observe::Hand::Right, false, false, 0);
        let base = UncaughtStrikeInput {
            env: &env,
            field: &Default::default(),
            seed: 7,
            play: 0,
            catcher: 0x0182,
            catcher_attrs: FielderAttrs::average(1),
            catcher_pos: home[1],
            first: 0x0183,
            others: &[],
            first_attrs: FielderAttrs::average(2),
            first_pos: home[2],
            batter_box: Vec3::new(-0.92, -0.05, 0.0),
            v_max: 8.2,
            tau: bb_agents::running::LEAGUE_TAU_S,
            recovery_s: 0.3,
            t_plate: 0.43,
            t_ball: 0.43,
            may_hold: false,
        };
        let clean = uncaught_third_race(&base);
        assert!(!clean.safe && clean.t_out.is_finite() && clean.t_out < clean.t_touch);
        assert!(
            clean.batter_track.len() > 2 && clean.cover_track.len() > 2 && clean.ball.len() > 2
        );

        // A very slow first baseman misses the throw so the batter beats it safely to first.
        let mut slow_first = base;
        slow_first.first_attrs.speed = 1.0;
        let wild = uncaught_third_race(&slow_first);
        assert!(wild.safe && !wild.t_out.is_finite());
    }

    #[test]
    fn uncaught_third_strike_runs_through_real_games_with_clean_stats_and_tracks() {
        let mut seen = 0usize;
        let mut outs_at_first = 0usize;
        let mut reached = 0usize;
        // He runs on about one in 120 games, so play on past 40 games until one has it.
        let mut games = 0usize;
        for seed in 0u64..600 {
            if seed >= 40 && seen > 0 {
                break;
            }
            games += 1;
            let mut g = crate::game::Game::new(seed, true);
            while let Some(step) = g.step_pitch() {
                let uncaught = step.batted.is_none()
                    && step.rules_events.iter().any(|e| {
                        matches!(e, bb_rules::Event::RunnerOut { runner, base: 1, kind: bb_rules::OutKind::Strikeout } if *runner == step.batter)
                            || matches!(e, bb_rules::Event::RunnerAdvanced { runner, from: 0, to: 1, cause: bb_rules::AdvanceCause::OnPlay } if *runner == step.batter)
                    });
                if !uncaught {
                    continue;
                }
                seen += 1;
                // A pitch in the dirt, or one that got past the catcher.
                assert!(
                    step.record.bounced || step.viz.loose.is_some(),
                    "seed {seed} play {} was caught clean",
                    step.play
                );
                let contest = step
                    .viz
                    .contests
                    .iter()
                    .find(|c| c.runner == step.batter && c.base == 1);
                assert!(
                    contest.is_some_and(|c| c.uncaught_third),
                    "missing uncaught third strike contest on seed {seed} play {}",
                    step.play
                );
                let track = step
                    .viz
                    .actors
                    .iter()
                    .find(|(id, _)| *id == step.batter)
                    .map(|(_, t)| t);
                assert!(
                    track.is_some_and(|t| t.len() > 2 && t.last().unwrap().1.y > 1.0),
                    "batter did not run toward first"
                );
                if step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::RunnerOut { runner, base: 1, kind: bb_rules::OutKind::Strikeout } if *runner == step.batter)) {
                    outs_at_first += 1;
                } else {
                    reached += 1;
                }
                // Replay timeline encodes cleanly with the batter running out of the box and
                // without steal/caught-stealing wording.
                let bytes = crate::timeline::encode(&step, &g.st, &g.rosters);
                let tl = flatbuffers::root::<bb_schema::tl::PlayTimeline>(&bytes).unwrap();
                let summary = tl.summary().unwrap_or("");
                assert!(
                    !summary.contains("caught stealing")
                        && !summary.contains("stole")
                        && !summary.contains("defensive indifference"),
                    "unexpected steal wording in uncaught third strike summary: {summary:?}"
                );
                assert!(
                    summary.contains("uncaught third strike") || summary.contains("out at first"),
                    "missing uncaught third strike wording in summary: {summary:?}"
                );
                assert!(
                    tl.actors()
                        .unwrap()
                        .iter()
                        .any(|a| a.agent() == step.batter && a.root().unwrap().len() > 2)
                );
            }
            assert!(
                g.res.warnings.is_empty(),
                "seed {seed} warnings: {:?}",
                g.res.warnings
            );
            let log_bytes = g.log_through(u32::MAX);
            let log = bb_schema::log::read(&log_bytes).unwrap();
            for p in &log.plays {
                let Some(events) = p.events() else { continue };
                assert!(
                    !events.iter().any(|e| {
                        e.body_type() == bb_schema::ev::EventBody::StolenBaseAttempt
                            && e.body_as_stolen_base_attempt()
                                .is_some_and(|a| a.to_base() == 1)
                    }),
                    "seed {seed} play {} emitted StolenBaseAttempt to first",
                    p.play_index()
                );
            }
            let book = bb_stats::game::game_book(&log_bytes).unwrap();
            assert_eq!(book.base_mismatches, 0, "seed {seed} base mismatch");
        }
        eprintln!(
            "uncaught 3rd strikes in {games} games: {seen} (outs at 1B: {outs_at_first}, reached: {reached})"
        );
        assert!(
            seen >= 1,
            "no uncaught third strikes found in {games} games"
        );
    }
}
