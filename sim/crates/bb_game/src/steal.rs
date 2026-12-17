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

use crate::play::{FielderAttrs, base_pos, run_dist, run_time};

/// Base path, m (90 ft).
const BASE_L: f64 = 27.432;
use bb_math::{KeyedRng, Purpose, RngKey, Vec3, m};
use bb_physics::flight::FlightEnv;
use bb_physics::throw::{THROW_MAX_ELEV, fly_throw, solve_throw, throw_frame, throw_state};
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
/// A throw arriving farther than this from the bag gets past the cover man, m [E]: his
/// receiving reach (`live::RECEIVE_REACH`, 1.5 m) plus about a step and a half he has time
/// for while the ball is in the air. The runner is then safe (taking another base on the
/// loose ball is not built).
pub const STEAL_WILD_M: f64 = 3.0;
/// The runner is safe once his leading foot is this close to the bag, m: the live play's
/// `ON_BAG_TAG_M`, the same rule a tag at a base uses there.
pub const ON_BAG_M: f64 = 0.3;
/// How much later a sliding runner touches the bag than one running through it, s [S]:
/// Ficklin, Dapena & Brunfeldt (2016, J Sport Health Sci 5:356, PMC6188574), nine Division I
/// players stealing second from a 13 ft lead over 22.9 m: run through (toe past the front of
/// the base) 3.28 s, head-first slide (first contact) 3.33 s, feet-first 3.40 s. Head-first
/// first, then feet-first.
pub const SLIDE_EXTRA_S: [f64; 2] = [0.05, 0.12];
/// Share of slides into second that go head-first [S]: Sports Info Solutions 2024, every
/// tracked slide into second, 30% head-first, 68% feet-first, 2% other (taken as feet-first).
/// Drawn per attempt; the sim's runners have no slide of their own yet.
pub const HEAD_FIRST_SHARE: f64 = 0.30;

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
/// The typical fielder's `tag_apply_s` (`FielderAttrs::average`), s.
pub const TYPICAL_TAG_APPLY_S: f64 = 0.25;
/// A throw that hits the ground before the bag must be picked off the hop before the tag:
/// the softball study's throws in the dirt took 0.45 s against 0.21 s for the ideal ones,
/// 0.24 s more. [S]
pub const TAG_DIRT_EXTRA_S: f64 = 0.24;

/// Sub-index of the slide draw in a stealing runner's `AgentPolicy` stream.
pub const SLIDE_DRAW_SUB: u32 = 2;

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
    /// When the cover man knows the pitch was not hit and breaks for the bag, s.
    pub t_cover_go: f64,
}

/// How the race came out, with what a viewer and the lab need.
#[derive(Clone, Debug, PartialEq)]
pub struct StealRace {
    pub runner: AgentId,
    pub t_start: f64,
    pub head_first: bool,
    pub from: u8,
    pub safe: bool,
    /// When his foot reaches the bag (he is safe from then on), s.
    pub t_touch: f64,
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

/// Run the race (agent-models §4, §6.1; rules-spec §8).
pub fn race(inp: &StealInput) -> StealRace {
    on_pitch(inp, 0.0)
}

/// Extra glove travel to the exchange point outside the receiving pocket, at
/// the same sweep speed as a tag. A block also needs a pickup off the ground.
pub fn recovery_s(at: Vec3, bounced: bool) -> f64 {
    let reach = m::hypot(at.x, at.z - 0.9);
    (reach - 0.3).max(0.0) * TAG_SWEEP_S_PER_M + if bounced { TAG_DIRT_EXTRA_S } else { 0.0 }
}

pub(crate) fn on_pitch(inp: &StealInput, recovery: f64) -> StealRace {
    // The runner's touch: his foot within `ON_BAG_M` of the bag, at his own speed law.
    let goal = (inp.from + 1) as f64 * BASE_L - ON_BAG_M;
    let (mut lo, mut hi) = (inp.shuffle.steal_go_s, inp.shuffle.steal_go_s + 20.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if runner_s(inp, mid) >= goal { hi = mid } else { lo = mid }
    }
    // He slides into the bag, which costs him time against running through it.
    let mut rs = KeyedRng::new(RngKey { game_seed: inp.seed, play_index: inp.play, agent_id: inp.runner, purpose: Purpose::AgentPolicy, sub_index: SLIDE_DRAW_SUB });
    let head_first = rs.uniform() < HEAD_FIRST_SHARE;
    let t_touch = hi + SLIDE_EXTRA_S[if head_first { 0 } else { 1 }];
    let dist_at_catch_ft = ((inp.from + 1) as f64 * BASE_L - runner_s(inp, inp.t_catch)) / 0.3048;

    throw_to(inp, inp.from + 1, t_touch, head_first, recovery, dist_at_catch_ft)
}

/// Same flight, cover and glove sweep on either side of the runner.
pub(crate) fn throw_to(inp: &StealInput, base: u8, t_touch: f64, head_first: bool, recovery: f64, dist_at_catch_ft: f64) -> StealRace {
    let bag = base_pos(base);
    let back = base == inp.from;
    // The catcher: his exchange, then a full-effort throw at the bag, knee-high.
    let mut r = KeyedRng::new(RngKey { game_seed: inp.seed, play_index: inp.play, agent_id: inp.catcher, purpose: Purpose::ThrowExecution, sub_index: 0 });
    let scale = inp.catcher_attrs.transfer / bb_agents::throwing::INFIELD_SET_TRANSFER_50_S;
    let exchange_s = if back { recovery } else { recovery + (CATCHER_EXCHANGE_50_S * scale + CATCHER_EXCHANGE_SIGMA_S * r.truncated_normal(bb_agents::motor::TRUNC_SIGMA)).max(0.3) };
    let t_release = inp.t_catch + exchange_s;
    let tgt = Vec3::new(bag.x, bag.y, STEAL_THROW_Z);
    let r0 = crate::live::throw_release_point(inp.catcher_pos, tgt, inp.catcher_attrs.throws);
    let d = m::hypot(tgt.x - r0.x, tgt.y - r0.y);
    let v_aim = inp.catcher_attrs.arm;
    let elev = solve_throw(&throw_frame(inp.env, tgt - r0), r0.z, STEAL_THROW_Z, d, v_aim).map(|s| s.elev).unwrap_or(THROW_MAX_ELEV);
    let ex = bb_agents::motor::execute_throw(v_aim, &bb_agents::motor::ThrowNoise::new(inp.catcher_attrs.arm_sigma), &mut r);
    let h = Vec3::new(tgt.x - r0.x, tgt.y - r0.y, 0.0).normalized().rotate(Vec3::Z, ex.yaw_err);
    let tr = fly_throw(inp.env, throw_state(r0, h, ex.speed, elev), t_release, t_release + 5.0);
    // Where it passes the bag: its nearest point to the bag over the ground (or where it
    // lands, if short).
    let mut best = (f64::INFINITY, t_release, r0);
    let mut ball = Vec::new();
    let mut t = t_release;
    let t_end = tr.last().t;
    while t <= t_end + 1e-9 {
        let (p, _) = tr.at(t.min(t_end));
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

    // The cover man: from his spot to the bag, leaving on the break or the pitch, or the pickoff sign.
    let ca = &inp.cover_attrs;
    let to_bag = Vec3::new(bag.x - inp.cover_pos.x, bag.y - inp.cover_pos.y, 0.0);
    let d_cover = to_bag.norm();
    let t_cover_bag = inp.t_cover_go + run_time(d_cover, ca.speed, ca.tau_a);
    let mut cover_track = vec![(inp.t_cover_go, inp.cover_pos)];
    let mut tc = inp.t_cover_go + 0.05;
    while tc < t_cover_bag {
        let s = run_dist(tc - inp.t_cover_go, ca.speed, ca.tau_a).min(d_cover);
        cover_track.push((tc, inp.cover_pos + to_bag.normalized() * s));
        tc += 0.05;
    }
    cover_track.push((t_cover_bag, Vec3::new(bag.x, bag.y, 0.0)));

    // His catch, then the tag at the bag's front edge toward the runner: `tag_apply_s` for a
    // ball within his tag reach of it, and a step for the rest.
    let wild = off_m > STEAL_WILD_M;
    let t_receive = t_ball.max(t_cover_bag);
    let toward_runner = (base_pos(if back { (base + 1) % 4 } else { inp.from }) - bag).normalized();
    let tag_pt = Vec3::new(bag.x, bag.y, 0.1) + toward_runner * 0.2;
    let glove = (at_bag - tag_pt).norm();
    let reach = ca.throw_choice.tag_reach_m;
    let step = (glove - reach).max(0.0);
    // The glove's sweep from the catch to the tag point (within his reach), a pick of a
    // throw that hit the ground short of the bag, and a step for a ball beyond his reach.
    let short = at_bag.z < 0.05 && off_m > 0.0;
    let tag_s = TAG_FLOOR_S * ca.tag_apply_s / TYPICAL_TAG_APPLY_S
        + TAG_SWEEP_S_PER_M * glove.min(reach)
        + if short { TAG_DIRT_EXTRA_S } else { 0.0 }
        + if step > 0.0 { run_time(step, ca.speed, ca.tau_a) } else { 0.0 };
    let t_tag = if wild { f64::INFINITY } else { t_receive + tag_s };
    let safe = t_touch <= t_tag;
    StealRace {
        runner: inp.runner,
        t_start: inp.shuffle.steal_go_s,
        head_first,
        from: inp.from,
        safe,
        t_touch,
        t_tag,
        exchange_s,
        t_release,
        release_speed: ex.speed,
        t_receive,
        receive_at: at_bag,
        off_m,
        t_cover_bag,
        pop_s: t_ball - inp.t_catch,
        dist_at_catch_ft,
        gain_at_catch_ft: (runner_s(inp, inp.t_catch) - inp.primary_s) / 0.3048,
        ball,
        cover_track,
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
            t_cover_go: 0.43 + crate::play::IF_REACTION_S,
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
    // a throw near the tag point is tagged in about the study's 0.21 s, a high or wide one
    // later, and the spread is about the 0.12 s Suzuki et al. (2019) measured.
    #[test]
    fn the_tag_takes_longer_the_farther_the_glove_must_travel() {
        let env = FlightEnv::default_env();
        let (mut near, mut far, mut all) = (Vec::new(), Vec::new(), Vec::new());
        for play in 0..600 {
            let r = race(&input(&env, 7, play, bb_observe::Hand::Right, 8.69));
            if !r.t_tag.is_finite() { continue; }
            let tag = r.t_tag - r.t_receive;
            let bag = base_pos(2);
            let tag_pt = Vec3::new(bag.x, bag.y, 0.1) + (base_pos(1) - bag).normalized() * 0.2;
            let d = (r.receive_at - tag_pt).norm();
            if d < 0.4 && r.receive_at.z > 0.05 { near.push(tag) } else if d > 1.0 { far.push(tag) }
            all.push(tag);
        }
        let mean = |v: &Vec<f64>| v.iter().sum::<f64>() / v.len() as f64;
        let sd = { let m = mean(&all); (all.iter().map(|x| (x - m).powi(2)).sum::<f64>() / all.len() as f64).sqrt() };
        eprintln!("near {:.3} ({}), far {:.3} ({}), all {:.3} sd {sd:.3}", mean(&near), near.len(), mean(&far), far.len(), mean(&all));
        assert!(!near.is_empty() && (mean(&near) - 0.21).abs() < 0.03, "near {:.3}", mean(&near));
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
            assert!((r.dist_at_catch_ft - 54.67).abs() < 1.5, "{:.1} ft at the catch", r.dist_at_catch_ft);
            assert!(r.t_cover_bag < r.t_receive + 1e-9 && r.t_cover_bag < r.t_release + 1.2, "cover at {:.2}, ball at {:.2}", r.t_cover_bag, r.t_receive);
            assert!(r.t_touch > r.t_release && r.t_touch < 0.43 + 2.5, "touch at {:.2}", r.t_touch);
        }
    }
}
