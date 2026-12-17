//! PlayTimeline encoding (data-formats §5): what a client needs to play back one pitch.
//! Encodes the ball and actor root tracks, markers, telemetry, and the view state after
//! the play.
//!
//! When the game records visualization data (`Game::new(seed, true)`), the ball track after
//! contact is the **realized** ball (fielded, held, thrown) and every fielder and runner has a
//! root track. Without it, only the batted ball's free path is known and there are no actors.

#[path = "timeline_running.rs"]
mod running;
pub use running::encode_pickoff;
use running::{actor_tracks, view_after};
use bb_math::Vec3;
use bb_physics::ground::Segment;
use bb_rules::{Half, RulesState};
use bb_schema::tl::{self, BallKnot, BallMode, MarkerKind};
use bb_schema::{Vec3f, ss};
use flatbuffers::FlatBufferBuilder;

use crate::game::PitchStep;

/// Mirror the client's slide entry speed and lead time (NoteSlides, SlideStartS).
/// A distant force or a runner checking up should not pull him onto the bag.
fn finish_slide_at_second(track: &mut Vec<(f64, Vec3)>, call: &crate::umpire::OutCall) {
    let [.., (prior_t, prior), (last_t, last)] = track.as_slice() else { return };
    let bag = crate::play::base_pos(2);
    let speed = ((bag - *prior).norm() - (bag - *last).norm()) / (last_t - prior_t);
    let remaining = bag - call.at;
    let distance = remaining.norm();
    if speed < 5.0 || distance > speed * 0.42 || distance < 0.04 || *last_t > call.t_out {
        return;
    }
    if (*last_t as f32) < call.t_out as f32 {
        track.push((call.t_out, call.at));
    }
    // Shed half the approach speed in the dirt [E], then brace against the bag.
    // Sample the constant deceleration so linear playback keeps the entry speed.
    let duration = distance / (0.75 * speed);
    for i in 1..=6 {
        let u = f64::from(i) / 6.0;
        track.push((call.t_out + duration * u, call.at + remaining * (u * (4.0 - u) / 3.0)));
    }
}

fn v3f(v: Vec3) -> Vec3f {
    Vec3f::new(v.x as f32, v.y as f32, v.z as f32)
}

/// Umpire signal latency, s: how long after a judgment the players have it (rules-spec §1.3,
/// `T_signal`).
pub const UMPIRE_SIGNAL_S: f64 = 0.2;
/// Presentation only [E]: after the call of ball four or a hit batter, how long before the
/// batter and forced runners start for their bases, s.
pub const AWARD_REACTION_S: f64 = 0.4;
/// Timeline bat-sample grid step, s (shared by swings and takes for bit-for-bit Q42 sameness).
const BAT_SAMPLE_DT_S: f64 = 0.005;
/// Minimum C¹ handoff duration from the pitch-independent pre-swing load into the swing's own
/// 3D trajectory, s [E] (prevents any snap when `t_start - t_decide` is small, review P3-1).
const LOAD_HANDOFF_MIN_S: f64 = 0.050;

/// Encode one pitch's timeline as a finished `BBTL` FlatBuffer.
pub fn encode(step: &PitchStep, st: &RulesState, rosters: &crate::roster::Rosters) -> Vec<u8> {
    let mut fbb = FlatBufferBuilder::with_capacity(16 * 1024);
    let rec = &step.record;
    // Ball track: the pitch, then each batted-ball segment.
    let mut segs = Vec::new();
    let t_contact = rec.contact_state.map(|c| c.0);
    {
        let knots: Vec<BallKnot> = step
            .pitch_flight
            .knots
            .iter()
            .filter(|k| t_contact.map(|tc| k.t <= tc).unwrap_or(true))
            .map(|k| BallKnot::new(k.t as f32, &v3f(k.s.r), &v3f(k.s.v)))
            .collect();
        // End the pitch exactly at contact, so the batted ball starts where the pitch stops.
        let mut knots = knots;
        if let Some(tc) = t_contact {
            let (r, v) = step.pitch_flight.at(tc);
            knots.push(BallKnot::new(tc as f32, &v3f(r), &v3f(v)));
        }
        let kv = fbb.create_vector(&knots);
        let spin = v3f(rec.release.w);
        segs.push(tl::BallSegment::create(&mut fbb, &tl::BallSegmentArgs { mode: BallMode::Flight, holder: 0, knots: Some(kv), spin_radps: Some(&spin) }));
    }
    let realized = &step.viz.batted;
    if realized.len() >= 2 {
        // The ball as it actually went: sampled positions. Each knot's velocity is the
        // smaller of the slopes on its two sides, per axis, and zero where they disagree
        // (minmod), so the Hermite curve never overshoots a sample: a grounder does not dip
        // under the turf before a pickup, and a caught ball stops in the glove.
        let n = realized.len();
        let p = |i: usize| Vec3::new(realized[i][1], realized[i][2], realized[i][3]);
        let slope = |i: usize| (p(i + 1) - p(i)) / (realized[i + 1][0] - realized[i][0]).max(1e-6);
        let minmod = |a: f64, b: f64| if a * b <= 0.0 { 0.0 } else if a.abs() < b.abs() { a } else { b };
        let knots: Vec<BallKnot> = (0..n)
            .map(|i| {
                let v = if i == 0 {
                    slope(0)
                } else if i == n - 1 {
                    slope(n - 2)
                } else {
                    let (a, b) = (slope(i - 1), slope(i));
                    Vec3::new(minmod(a.x, b.x), minmod(a.y, b.y), minmod(a.z, b.z))
                };
                BallKnot::new(realized[i][0] as f32, &v3f(p(i)), &v3f(v))
            })
            .collect();
        let kv = fbb.create_vector(&knots);
        segs.push(tl::BallSegment::create(&mut fbb, &tl::BallSegmentArgs { mode: BallMode::Flight, holder: 0, knots: Some(kv), spin_radps: None }));
    } else if let Some(path) = &step.batted {
        for seg in &path.segments {
            let (mode, knots, spin): (BallMode, Vec<BallKnot>, Vec3) = match seg {
                Segment::Flight { tr, .. } => (BallMode::Flight, tr.knots.iter().map(|k| BallKnot::new(k.t as f32, &v3f(k.s.r), &v3f(k.s.v))).collect(), tr.first().s.w),
                Segment::Roll { t0, t_stop, .. } => {
                    let mut ks = Vec::new();
                    let mut t = *t0;
                    while t < *t_stop {
                        let (r, v) = path.at(t);
                        ks.push(BallKnot::new(t as f32, &v3f(r), &v3f(v)));
                        t += 0.05;
                    }
                    let (r, v) = path.at(*t_stop);
                    ks.push(BallKnot::new(*t_stop as f32, &v3f(r), &v3f(v)));
                    (BallMode::Rolling, ks, Vec3::ZERO)
                }
            };
            let kv = fbb.create_vector(&knots);
            let sp = v3f(spin);
            segs.push(tl::BallSegment::create(&mut fbb, &tl::BallSegmentArgs { mode, holder: 0, knots: Some(kv), spin_radps: Some(&sp) }));
        }
    }
    // A home run ball flies on past the fence to where it comes down. The play was over as
    // it cleared (the `BallDead` marker); this is for the eye to follow. (A foul over the
    // fence by a pole, or a ball bounding over it, has the flight too, but a client leaves
    // such a ball at the fence, so its track ends there as before.)
    let beyond = step.viz.beyond.as_ref().filter(|_| step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::BallDead { reason: bb_rules::DeadBall::HomeRun })));
    if let Some(tr) = beyond {
        // A knot every 0.05 s and the last (each has its velocity, so the curve between holds).
        let n = tr.knots.len();
        let knots: Vec<BallKnot> = tr.knots.iter().enumerate().filter(|(i, _)| i % 10 == 0 || i + 1 == n).map(|(_, k)| BallKnot::new(k.t as f32, &v3f(k.s.r), &v3f(k.s.v))).collect();
        let kv = fbb.create_vector(&knots);
        let sp = v3f(tr.first().s.w);
        segs.push(tl::BallSegment::create(&mut fbb, &tl::BallSegmentArgs { mode: BallMode::Flight, holder: 0, knots: Some(kv), spin_radps: Some(&sp) }));
    }
    let segv = fbb.create_vector(&segs);
    let ball = tl::BallTrack::create(&mut fbb, &tl::BallTrackArgs { segments: Some(segv) });

    // Assemble each runner’s motion from his primary lead. Prepend the move
    // from the bag during the set below (agent-models §6.1).
    // Other actors keep their starting positions until their sampled live-ball tracks begin.
    let mut tracks: Vec<(u16, Vec<(f64, Vec3)>)> = step
        .viz
        .standing
        .iter()
        .map(|(id, at)| {
            let mut v = vec![(0.0, *at)];
            if let Some(s) = step.viz.actors.iter().find(|(a, s)| a == id && !s.is_empty()).map(|x| &x.1) {
                if s[0].0 <= 0.0 {
                    return (*id, s.clone());
                }
                v.push(((s[0].0 - 0.02).max(0.0), *at));
                // The realized positions, as the live simulator had them (the batter's run out
                // of his box included: `live::Sim::runner_pos`).
                v.extend(s.iter().copied());
            }
            (*id, v)
        })
        .collect();
    // The first knot holds before the set. The batter and defense cannot
    // infer a take or contact from the runner's approach to his lead.
    let delivery = &step.viz.delivery;
    if let Some(set) = delivery.set {
        for &(id, base) in &delivery.leads {
            if let Some((_, track)) = tracks.iter_mut().find(|(a, _)| *a == id) {
                let hold = (delivery.first_move - 0.15).min(track[0].0 - 0.05);
                track.splice(..0, [(set, crate::play::base_pos(base)), (hold, track[0].1)]);
            }
        }
        if delivery.leads.iter().any(|&(_, b)| b == 1) {
            let first = &mut tracks[2].1;
            first.insert(0, (delivery.first_move, crate::play::base_pos(1)));
        }
    }
    let mut t_end = match realized.last() {
        Some(k) if realized.len() >= 2 => k[0],
        _ => step.batted.as_ref().map(|p| p.t_end()).unwrap_or(step.pitch_flight.last().t),
    };
    // Where the play itself ends, before any runner's track: on a pitch with no live ball a
    // runner's take (his walk back to his lead) runs on after it, and an awarded base's jog
    // must not wait for that (review 2026-11-30 P3-1).
    let t_pitch_end = t_end;
    t_end = tracks.iter().filter_map(|(_, v)| v.last().map(|k| k.0)).fold(t_end, f64::max);
    // Bases awarded with the ball dead (a walk, a hit batter, a home run, a ball out of
    // play): the runners jog to them after the play. This is presentation only: the rules
    // have already put them there, and nothing here feeds back into the game.
    const JOG_MPS: f64 = 6.0;
    // A home run is a trot, not a jog to a base: 109.7 m in about 23 s, a typical major-league
    // home-run trot (A16; the client's jog clip reads 6 m/s as a run).
    const HR_TROT_MPS: f64 = 4.8;
    let home_run = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::PlateAppearanceEnded { result: bb_rules::PaResult::HomeRun, .. }));
    let pace = if home_run { HR_TROT_MPS } else { JOG_MPS };
    const BASE_L: f64 = 27.432;
    // On ball four or a hit batter nobody moves until the umpire's call: it comes when the
    // catcher has the ball (the pitch's end), reaches the players after the signal latency
    // (rules-spec §1.3), and they take a moment to react (drop the bat, look, go).
    // (A home run or a ball out of play is already over by `t_end`: they go 0.4 s after.)
    let t_call = step.pitch_flight.last().t + UMPIRE_SIGNAL_S;
    let t_after = if step.batted.is_none() { t_pitch_end } else { t_end } + 0.4;
    for e in &step.rules_events {
        let bb_rules::Event::RunnerAdvanced { runner, from, to, cause } = e else { continue };
        if matches!(cause, bb_rules::AdvanceCause::OnPlay | bb_rules::AdvanceCause::Steal) || to <= from {
            continue;
        }
        let t_jog = match cause {
            bb_rules::AdvanceCause::Walk | bb_rules::AdvanceCause::HitByPitch => t_after.max(t_call + AWARD_REACTION_S),
            _ => t_after,
        };
        let Some((_, track)) = tracks.iter_mut().find(|(id, _)| id == runner) else { continue };
        // Never before his own take has stopped (his shuffle's braking can outlast the call).
        let t_jog = t_jog.max(track.last().unwrap().0);
        let (s_lo, s_hi) = (*from as f64 * BASE_L, *to as f64 * BASE_L);
        // Where he already is on the base path (a batter may be past first when the ball
        // clears the fence, a runner on a walk is off the base with his lead): the nearest
        // point of his awarded stretch.
        let here = track.last().unwrap().1;
        let mut s0 = s_lo;
        // (A runner who never moved is at his lead, not on the base: start from there too.)
        {
            let mut best = f64::INFINITY;
            let mut s = s_lo;
            while s <= s_hi {
                let d = (crate::live::path_pos(s) - here).norm();
                if d < best {
                    (best, s0) = (d, s);
                }
                s += 0.25;
            }
        }
        // He stands where he is until he goes (root tracks interpolate linearly, so without
        // this knot he would drift toward the base path from the moment of release), then
        // steps onto the path and jogs along it.
        // (When his take ends just as he goes, its last knot is already this one: two knots at
        // one time would break the sampler's strict order.)
        if t_jog > track.last().unwrap().0 {
            track.push((t_jog, here));
        }
        let t_on = t_jog + (crate::live::path_pos(s0) - here).norm() / pace;
        if t_on > t_jog {
            track.push((t_on, crate::live::path_pos(s0)));
        }
        let mut k = 1;
        loop {
            let s = (s0 + pace * 0.1 * k as f64).min(s_hi);
            track.push((t_on + 0.1 * k as f64, crate::live::path_pos(s)));
            if s >= s_hi {
                break;
            }
            k += 1;
        }
        t_end = t_end.max(track.last().unwrap().0);
    }
    // A dive the play ended during (the deciding fact can come on the dive's own tick): the
    // diver finishes his lunge to where his body lands and lies there until he is up, and
    // the clip lasts until then. Presentation only, like the jogs above.
    for &(t, id, _, land) in &step.viz.dives {
        let up = t + crate::live::DIVE_GETUP_S;
        let Some((_, track)) = tracks.iter_mut().find(|(a, _)| *a == id) else { continue };
        let last = track.last().unwrap().0;
        if last < up {
            if last < t + crate::live::DIVE_LUNGE_S {
                track.push((t + crate::live::DIVE_LUNGE_S, land));
            }
            track.push((up, land));
            t_end = t_end.max(up);
        }
    }
    // A runner's dive back the play ended during: he lies on the bag until he is up, and the
    // clip lasts until then (agent-models §6.4, "Diving back"). Presentation only.
    for d in &step.viz.runner_dives {
        let Some((_, track)) = tracks.iter_mut().find(|(a, _)| *a == d.agent) else { continue };
        let (last_t, last_p) = *track.last().unwrap();
        if d.t_up.is_finite() && last_t < d.t_up {
            // On the bag if his hand got there; otherwise where he was put out (review P2-2).
            track.push((d.t_up, if d.touched { d.hand_end } else { last_p }));
            t_end = t_end.max(d.t_up);
        }
    }
    // A runner already committed to sliding into second carries through the force.
    // Extend only the copied presentation track. The live runner stays retired and
    // the umpire's position and time still describe the actual out.
    for event in &step.rules_events {
        let bb_rules::Event::RunnerOut { runner, base: 2, kind: bb_rules::OutKind::Force } = event else { continue };
        let Some(call) = step.calls.iter().find(|c| c.runner == *runner && c.base == 2) else { continue };
        let Some((_, track)) = tracks.iter_mut().find(|(id, _)| id == runner) else { continue };
        finish_slide_at_second(track, call);
        t_end = t_end.max(track.last().unwrap().0);
    }
    // The play is not over for a viewer until the umpire has signalled its last out.
    t_end = step.calls.iter().map(|c| c.t_call()).fold(t_end, f64::max);
    // Braking can end within a fraction of a tick of an awarded jog.
    // Keep a strict ordering at the precision the client receives.
    for (_, track) in &mut tracks {
        track.dedup_by_key(|k| k.0 as f32);
    }
    let actors = actor_tracks(&mut fbb, &tracks);

    // Bat (PLAN D23, Q42): every pitch starts in that batter's own static stance and performs
    // an identical smooth pre-swing load up to `t_decide` (zero telegraphing). On a take it
    // holds briefly and eases back to stance; on a swing it blends cleanly from the load pose
    // at `t_decide` into `sw.at(t_start)` and follows the continuous 3D trajectory all the way
    // through decelerating follow-through (`sw.t_end()`, or `t_brake + BRAKE_S` on a check).
    let quat_from_x = |a: Vec3| {
        // Shortest rotation taking +X to the unit vector `a` (bat axis = rot · +X).
        let (c, w) = (Vec3::new(0.0, -a.z, a.y), 1.0 + a.x);
        let q = if w < 1e-6 { (0.0, 0.0, 1.0, 0.0) } else { (c.x, c.y, c.z, w) };
        let n = bb_math::m::sqrt(q.0 * q.0 + q.1 * q.1 + q.2 * q.2 + q.3 * q.3);
        bb_schema::Quatf::new((q.0 / n) as f32, (q.1 / n) as f32, (q.2 / n) as f32, (q.3 / n) as f32)
    };
    let mut bat_samples: Vec<tl::BatSample> = Vec::new();
    let batter_spot = step.viz.standing.last().map(|(_, at)| *at);
    let batter_attrs = step.viz.batter_attrs.as_ref();
    if let (Some(at), Some(ba)) = (batter_spot, batter_attrs) {
        use bb_agents::swing::{
            BRAKE_S, PRE_SWING_LOAD_S, TAKE_HOLD_END_S, TAKE_RETURN_S, SwingTemplate,
            default_launch_target, load_bat_pose, load_bat_state, spherical_axis_omega,
        };
        let def_launch = default_launch_target(ba, at);
        let side = SwingTemplate::side(ba.bats);
        if let Some(sw) = &rec.swing {
            use bb_physics::contact::BatPose;
            let t0 = sw.t_start();
            let t1 = match sw.t_brake {
                Some(tb) => (tb + BRAKE_S).min(sw.t_end()),
                None => sw.t_end(),
            };
            let t_dec = rec.t_decide.min(t0).max(0.0);
            // Smooth C¹ handoff from continuing pre-swing load into `sw.state_at(t)` over at
            // least `LOAD_HANDOFF_MIN_S` (review P3-1), always finishing before the ±25 ms
            // contact window so contact and follow-through are 100% pure `sw.at(t)`.
            let t_blend_end = t0.max((t_dec + LOAD_HANDOFF_MIN_S).min(sw.t_c - 0.040)).min(t1);
            let n_total = (t1.max(0.0) / BAT_SAMPLE_DT_S).ceil().max(1.0) as usize;
            for i in 0..=n_total {
                let t = ((i as f64) * BAT_SAMPLE_DT_S).min(t1);
                let (knob, axis) = if t <= t_dec {
                    // Phase 1: 0 .. t_dec (pitch-independent load, bit-for-bit identical to takes).
                    load_bat_pose(ba, at, def_launch, t, PRE_SWING_LOAD_S, None)
                } else if t < t_blend_end {
                    // Phase 2: C¹ quintic blend from continuing load pose into `sw.state_at(t)`.
                    let u = ((t - t_dec) / (t_blend_end - t_dec).max(1e-6)).clamp(0.0, 1.0);
                    let w = u * u * u * (10.0 - 15.0 * u + 6.0 * u * u);
                    let (kl, azl, ell) = load_bat_state(ba, at, def_launch, t, PRE_SWING_LOAD_S, None);
                    let (ks, azs, els) = sw.state_at(t);
                    let knob = kl + (ks - kl) * w;
                    let az = azl + (azs - azl) * w;
                    let el = ell + (els - ell) * w;
                    let (axis, _) = spherical_axis_omega(az, el, 0.0, 0.0, side);
                    (knob, axis)
                } else {
                    // Phase 3: exact continuous 3D swing through contact and follow-through.
                    let k = sw.at(t);
                    (k.knob, k.axis)
                };
                bat_samples.push(tl::BatSample::new(t as f32, &v3f(knob), &quat_from_x(axis)));
            }
        } else {
            // Taken pitch (Q42, review P3-2): identical integer-indexed pre-swing load up to
            // `t_decide`, holds until `max(TAKE_HOLD_END_S, t_decide + 0.02)`, then eases back.
            let hold_end = TAKE_HOLD_END_S.max(rec.t_decide + 0.02);
            let t_end = hold_end + TAKE_RETURN_S;
            let n = (t_end / BAT_SAMPLE_DT_S).ceil() as usize;
            bat_samples.extend((0..=n).map(|i| {
                let t = ((i as f64) * BAT_SAMPLE_DT_S).min(t_end);
                let (knob, axis) = load_bat_pose(ba, at, def_launch, t, PRE_SWING_LOAD_S, Some((hold_end, TAKE_RETURN_S)));
                tl::BatSample::new(t as f32, &v3f(knob), &quat_from_x(axis))
            }));
        }
    }
    let bat = if bat_samples.is_empty() {
        None
    } else {
        let sv = fbb.create_vector(&bat_samples);
        Some(tl::BatTrack::create(&mut fbb, &tl::BatTrackArgs { agent: st.batter, model_id: 0, samples: Some(sv) }))
    };

    // Markers.
    let mut mk: Vec<(f64, MarkerKind, Vec3)> = vec![(0.0, MarkerKind::Release, rec.release.r)];
    if let Some(p) = rec.plate {
        mk.push((0.42, MarkerKind::PlateCross, p));
    }
    if let Some(sw) = &rec.swing {
        use bb_physics::contact::BatPose;
        mk.push((sw.t_start(), MarkerKind::SwingStart, sw.at(sw.t_start()).knob));
    }
    if let Some((tc, b)) = rec.contact_state {
        mk.push((tc, MarkerKind::Contact, b.r));
    }
    if let Some(path) = &step.batted {
        mk.extend(path.bounces.iter().map(|&(t, x, y)| (t, MarkerKind::Bounce, Vec3::new(x, y, 0.0))));
        mk.extend(path.walls.iter().map(|&(t, x, y)| (t, MarkerKind::WallHit, Vec3::new(x, y, 0.0))));
    }
    // Possession: who secured the ball and when, and each throw's release, by agent.
    let mut mk: Vec<(f64, MarkerKind, Vec3, u16)> = mk.into_iter().map(|(t, k, p)| (t, k, p, 0)).collect();
    if let Some(&(pitcher, mound)) = step.viz.standing.first() {
        mk.push((delivery.set.unwrap_or(delivery.first_move), MarkerKind::DeliveryStart, mound, pitcher));
        mk.push((delivery.first_move, MarkerKind::FirstStep, mound, pitcher));
    }
    mk.extend(step.viz.secured.iter().map(|&(t, id)| (t, MarkerKind::Catch, Vec3::ZERO, id)));
    mk.extend(step.viz.released.iter().map(|&(t, id)| (t, MarkerKind::ThrowRelease, Vec3::ZERO, id)));
    // Dives: the fielder leaves his feet (p = where) and is back on them (p = where he landed).
    mk.extend(step.viz.dives.iter().map(|&(t, id, from, _)| (t, MarkerKind::Dive, from, id)));
    mk.extend(step.viz.dives.iter().map(|&(t, id, _, land)| (t + crate::live::DIVE_GETUP_S, MarkerKind::DiveUp, land, id)));
    let mut marks: Vec<_> = mk
        .into_iter()
        .map(|(t, kind, p, agent)| {
            let pv = v3f(p);
            tl::Marker::create(&mut fbb, &tl::MarkerArgs { t: t as f32, kind, agent, base: 0, p: Some(&pv), margin_s: 0.0 })
        })
        .collect();
    if let Some((agent, base, t)) = step.viz.trail_touch {
        let p = v3f(crate::play::base_pos(base));
        for (time, kind) in [(t - 0.45, MarkerKind::SlideStart), (t, MarkerKind::BaseTouch)] {
            marks.push(tl::Marker::create(&mut fbb, &tl::MarkerArgs { t: time as f32, kind, agent, base, p: Some(&p), margin_s: 0.0 }));
        }
    }
    for r in &step.viz.steals {
        let base = r.from + 1;
        let bag = crate::play::base_pos(base);
        let slide = r.t_touch - 0.45;
        let mut mark = |t: f64, kind, agent, pos| {
            marks.push(tl::Marker::create(&mut fbb, &tl::MarkerArgs { t: t as f32, kind, agent, base, p: Some(&v3f(pos)), margin_s: 0.0 }));
        };
        if slide < r.t_tag {
            mark(slide, if r.head_first { MarkerKind::Dive } else { MarkerKind::SlideStart }, r.runner, bag);
        }
        if r.safe { mark(r.t_touch, MarkerKind::BaseTouch, r.runner, bag); }
        if r.t_tag.is_finite() {
            if let Some(&(_, cover)) = step.viz.secured.last() { mark(r.t_tag, MarkerKind::Tag, cover, bag); }
            t_end = t_end.max(r.t_tag);
        }
    }
    // Runners' dives back (agent-models §6.4, "Diving back"; data-formats §5.4): he leaves his
    // feet (p = where his hand is then), his hand touches the bag (p = the bag's point on his
    // path; only if it got there), he is up (p = where his hand was at the glide's end, which is
    // `DIVE_BACK_UP_S` before); `base` is the bag.
    for d in step.viz.runner_dives.iter().filter(|d| d.t_up.is_finite()) {
        let touch = d.touched.then_some((d.t_end, MarkerKind::BaseTouch, d.hand_end));
        for (t, kind, p) in [Some((d.t_leave, MarkerKind::Dive, d.hand_leave)), touch, Some((d.t_up, MarkerKind::DiveUp, d.hand_end))].into_iter().flatten() {
            let pv = v3f(p);
            marks.push(tl::Marker::create(&mut fbb, &tl::MarkerArgs { t: t as f32, kind, agent: d.agent, base: d.base, p: Some(&pv), margin_s: 0.0 }));
        }
    }
    if let Some((t, agent, pos)) = step.viz.first_base_call {
        let p = v3f(pos);
        marks.push(tl::Marker::create(&mut fbb, &tl::MarkerArgs {
            t: t as f32, kind: MarkerKind::FirstBaseCall, agent, base: 1, p: Some(&p), margin_s: 0.0,
        }));
    }
    // The umpire's out calls (rules-spec §1.3), at the moment he signals each.
    for c in &step.calls {
        let pv = v3f(c.at);
        marks.push(tl::Marker::create(
            &mut fbb,
            &tl::MarkerArgs { t: c.t_call() as f32, kind: MarkerKind::UmpireCall, agent: c.runner, base: c.base, p: Some(&pv), margin_s: c.margin_s.min(f32::MAX as f64) as f32 },
        ));
    }
    // The ball left the playing field (rules-spec §5.8): when it was dead, the point where it
    // crossed the boundary, and why in `base` (the event log's `DeadBallReason`: 1 out of play, a
    // throw; 2 home run; 3 ground-rule double; and, for presentation only, 4 a foul ball out of
    // play, which the log records as 1), so a client can cut back to the field, or after a foul
    // straight to the next pitch (owner's play, seed 3647 play 62).
    // An uncaught foul: only it scores a foul pitch (a caught foul fly is an out, and a throw
    // after it that goes out of play is a throw, kind 1; agy review 2026-11-16 P2-2).
    let foul = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::PitchResult { call: bb_rules::PitchCall::Foul, .. }));
    let reason = step.rules_events.iter().find_map(|e| match e {
        bb_rules::Event::BallDead { reason } => Some(match reason {
            bb_rules::DeadBall::OutOfPlay if foul => 4u8,
            bb_rules::DeadBall::OutOfPlay => 1u8,
            bb_rules::DeadBall::HomeRun => 2,
            bb_rules::DeadBall::GroundRuleDouble => 3,
        }),
        _ => None,
    });
    for f in &step.facts {
        if let bb_rules::Input::BallTouched { t, what: bb_rules::Touch::OutOfPlay { x, y, z, .. } } = *f {
            let pv = v3f(Vec3::new(x, y, z));
            marks.push(tl::Marker::create(&mut fbb, &tl::MarkerArgs { t: t as f32, kind: MarkerKind::BallDead, agent: 0, base: reason.unwrap_or(0), p: Some(&pv), margin_s: 0.0 }));
        }
    }
    let markv = fbb.create_vector(&marks);

    // Telemetry (SI; the client converts for display).
    let spin = v3f(rec.release.w);
    let (ev_, la, spray) = rec.batted.unwrap_or((0.0, 0.0, 0.0));
    let plate = rec.plate.unwrap_or(Vec3::ZERO);
    let telem = tl::Telemetry::create(
        &mut fbb,
        &tl::TelemetryArgs {
            release_speed_mps: rec.release.v.norm() as f32,
            projected_distance_m: rec.projected_distance_m.unwrap_or(0.0) as f32,
            spin_radps: Some(&spin),
            plate_x_m: plate.x as f32,
            plate_z_m: plate.z as f32,
            exit_velocity_mps: ev_ as f32,
            launch_angle_rad: la as f32,
            spray_angle_rad: spray as f32,
            pitch_type: bb_schema::PitchType(rec.ty as u8),
            zone_bottom_m: rec.zone.bottom as f32,
            zone_top_m: rec.zone.top as f32,
            zone_half_width_m: rec.zone.half_width as f32,
            plate_crossed: rec.plate.is_some(),
            pitch_call: match rec.call {
                crate::pa::Call::Ball => 1,
                crate::pa::Call::CalledStrike => 2,
                crate::pa::Call::SwingingStrike => 3,
                crate::pa::Call::Foul => 4,
                crate::pa::Call::FoulTip => 5,
                crate::pa::Call::InPlay => 6,
                crate::pa::Call::HitByPitch => 7,
            },
            ..Default::default()
        },
    );

    // View state after the play.
    let view = view_after(&mut fbb, st);
    let duration = beyond.map_or(t_end, |tr| t_end.max(tr.last().t)) as f32;
    let mut text = crate::describe::describe_scored(rec.call, rec.batted.map(|b| b.1.to_degrees()), &step.rules_events, &step.facts, Some(rosters), step.scorer_ruling);
    for r in &step.viz.steals {
        text.push_str(if r.safe { ", stolen base" } else { ", caught stealing" });
    }
    let summary = fbb.create_string(&text);
    // The sign is available at the decision tick. Both codes use 1 stop,
    // 2 go, leaving zero for absent information in older timelines.
    let beliefs = if step.viz.home_decisions.is_empty() {
        None
    } else {
        let decisions: Vec<_> = step.viz.home_decisions.iter().map(|d| {
            tl::RunnerDecision::create(&mut fbb, &tl::RunnerDecisionArgs {
                agent: d.runner, t: d.advice.available_at as f32, option: 1 + u8::from(d.go),
                margin_s: d.margin_s as f32,
                coach_signal: 1 + u8::from(d.advice.go),
            })
        }).collect();
        let runners = Some(fbb.create_vector(&decisions));
        Some(tl::Beliefs::create(&mut fbb, &tl::BeliefsArgs { runners, ..Default::default() }))
    };
    let root = tl::PlayTimeline::create(
        &mut fbb,
        &tl::PlayTimelineArgs {
            beliefs,
            play_index: step.play,
            duration_s: duration,
            ball: Some(ball),
            bat,
            actors,
            summary: Some(summary),
            batter: step.batter,
            markers: Some(markv),
            telemetry: Some(telem),
            view_after: Some(view),
            ..Default::default()
        },
    );
    fbb.finish(root, Some("BBTL"));
    fbb.finished_data().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Game;
    /// The position of a sampled root track at `t` (linear, held before and after), as the
    /// client's sampler reads it (bb_ffi `bb_timeline_sample`).
    fn at(track: &[(f64, bb_math::Vec3)], t: f64) -> bb_math::Vec3 {
        let i = track.iter().take_while(|k| k.0 <= t).count();
        if i == 0 {
            return track[0].1;
        }
        if i >= track.len() {
            return track[track.len() - 1].1;
        }
        let (a, b) = (track[i - 1], track[i]);
        a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0).max(1e-9))
    }

    #[test]
    fn close_force_at_second_finishes_the_slide_only_in_playback() {
        use bb_rules::{Event, Input, OutKind};
        // 7855/113 changed with the runners’ own speed and leads.
        let mut game = Game::new(803, true);
        let step = std::iter::from_fn(|| game.step_pitch()).find(|s| s.play == 142).unwrap();
        let [call] = step.calls.as_slice() else { panic!("expected one out") };
        assert!(step.rules_events.iter().any(|e| matches!(e,
            Event::RunnerOut { runner: 264, base: 2, kind: OutKind::Force })));
        assert_eq!(call.runner, 264);
        assert!((call.t_out - 3.6250).abs() < 0.001);
        assert!(step.facts.iter().any(|f| matches!(f,
            Input::BaseTouched { t, agent: 257, base: 1, holding_ball: false } if (*t - 4.5250).abs() < 0.001)));
        assert!(!step.facts.iter().any(|f| matches!(f, Input::BaseTouched { agent: 264, base: 2, .. })));
        assert!(matches!(step.viz.released.as_slice(), [(_, 134)]));
        let bag = crate::play::base_pos(2);
        let bytes = encode(&step, &game.st, &game.rosters);
        let live = &step.viz.actors.iter().find(|a| a.0 == call.runner).unwrap().1;
        assert!((live.last().unwrap().1 - bag).norm() > 3.0);
        let timeline = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
        let actor = timeline.actors().unwrap().iter().find(|a| a.agent() == call.runner).unwrap();
        let track: Vec<_> = actor.root().unwrap().iter().map(|k| {
            (k.t() as f64, Vec3::new(k.p().x() as f64, k.p().y() as f64, k.p().z() as f64))
        }).collect();
        assert!(track.windows(2).all(|w| w[0].0 < w[1].0));
        assert!((at(&track, call.t_out) - call.at).norm() < 0.001);
        // NoteSlides checks arrival every 20 ms and measures the preceding 200 ms.
        let arrival = (182..220).map(|k| k as f64 * 0.02).find(|&t| (at(&track, t) - bag).norm() <= 0.04).unwrap();
        assert!((at(&track, arrival - 0.1) - at(&track, arrival - 0.3)).norm() / 0.2 >= 5.0);
        assert!((at(&track, arrival + 0.2) - bag).norm() < 0.001);
    }

    // The owner's causality rule (agent-models §6.1; saved plays seed 58186 78 and 94): a
    // runner's motion before contact cannot depend on whether the pitch is hit. The same game
    // is played twice to the same pitch; in the second the batter's swing is made wild (the
    // swing-miss scale raised a thousandfold from that pitch on), so the ball is not hit. Up to
    // the moment of contact in the first, every runner is in the same place in both.
    #[test]
    fn a_runners_lead_is_the_same_whether_or_not_the_pitch_is_hit() {
        runners_do_the_same_before_contact_hit_or_missed(None);
    }

    // The same, with runners slow enough to choose a shorter lead than the league's (review
    // 2026-11-30 P2-1): the lead the live play starts from is the one chosen before the pitch,
    // not one chosen again after contact from the runner's own speed.
    #[test]
    fn a_slow_runners_lead_is_the_same_whether_or_not_the_pitch_is_hit() {
        runners_do_the_same_before_contact_hit_or_missed(Some(|_| 7.4));
    }

    fn runners_do_the_same_before_contact_hit_or_missed(speed: Option<fn(bb_rules::AgentId) -> f64>) {
        let new_game = |seed: u64| {
            let g = Game::new(seed, true);
            match speed {
                Some(f) => g.with_runner_speed(f),
                None => g,
            }
        };
        let mut checked = 0;
        for seed in [0u64, 1, 2] {
            let mut scout = new_game(seed);
            let mut candidates = Vec::new();
            while let Some(step) = scout.step_pitch() {
                let runners = step.viz.standing.iter().filter(|(id, _)| id & 0x80 == 0).count() > 1;
                if runners && step.record.contact_state.is_some() {
                    candidates.push(step.play);
                }
                if candidates.len() >= 6 {
                    break;
                }
            }
            for play in candidates {
                let mut hit = new_game(seed);
                let mut missed = new_game(seed);
                while hit.play < play {
                    if hit.step_pickoff().is_some() {
                        missed.step_pickoff().unwrap();
                        continue;
                    }
                    hit.step_pitch();
                    missed.step_pitch();
                }
                let mut missed = missed.map_matchups(|m| m.knobs.swing_miss *= 1000.0);
                let a = hit.step_pitch().unwrap();
                let b = missed.step_pitch().unwrap();
                assert_eq!(a.play, play);
                let Some((t_c, _)) = a.record.contact_state else { panic!("play {play} lost its contact") };
                if b.record.contact_state.is_some() {
                    continue;
                }
                for (id, track) in a.viz.actors.iter().filter(|(id, tr)| id & 0x80 == 0 && tr.first().is_some_and(|k| k.0 < 0.0)) {
                    let other = &b.viz.actors.iter().find(|(x, _)| x == id).expect("the runner has a track on the missed pitch").1;
                    assert!(track[0].0 < -0.5 && track[0].0 == other[0].0, "play {play}: tracks start at {} and {}", track[0].0, other[0].0);
                    // He starts where he stood before the pitch (his chosen primary lead).
                    let standing = a.viz.standing.iter().find(|(x, _)| x == id).expect("the runner stands before the pitch").1;
                    assert!((track[0].1 - standing).norm() < 1e-9, "seed {seed} play {play} runner {id:#x}: first knot {:?} is not where he stood {standing:?}", track[0].1);
                    // Every knot before contact is the same knot in both.
                    let before: Vec<_> = track.iter().filter(|k| k.0 < t_c).collect();
                    let other_before: Vec<_> = other.iter().filter(|k| k.0 < t_c).collect();
                    assert_eq!(before, other_before, "seed {seed} play {play} runner {id:#x}: the knots before contact differ");
                    // And as the client samples them: the hit track's last segment ends on the
                    // contact knot, the other's on the next 0.02 s knot, so straight lines
                    // across the shuffle's curve may differ there by a chord's sag, no more:
                    // a·Δt²/8 for the 0.02 s knots: 0.14 mm on the shuffle's ramp (3.0 m/s over
                    // 1.04 s, 2.9 m/s²) and 0.24 mm braking (`BRAKE_MPS2` 4.75 m/s²); 0.13 mm
                    // seen on seed 2 play 87 with the 2026-12-02 zone targets. The bound allows
                    // two segments' sag at the brake twice over.
                    let mut t = track[0].0 - 0.5;
                    while t <= t_c {
                        let (p, q) = (at(track, t), at(other, t));
                        assert!((p - q).norm() < 1e-3, "seed {seed} play {play} runner {id:#x} at {t:.2} s: {p:?} hit, {q:?} not");
                        t += 0.01;
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked >= 3, "only {checked} runners compared");
    }

    // A runner's lead is a shuffle, never a run, before the ball is hit (owner's play 78: "he
    // must scoot realistically and not break for home"), and it shows on every pitch: on a
    // pitch that is not hit he stops and goes back to his lead. The one exception is a forced
    // runner with two out and a full count, who goes with the pitch (agent-models §6.1).
    #[test]
    fn a_runner_shuffles_on_every_pitch_and_never_breaks_before_contact() {
        let sh = bb_agents::running::ShuffleParams::default();
        let (mut takes, mut hits, mut goes) = (0, 0, 0);
        // Games from seed 3 on until enough pitches with runners on (how many a game has moves
        // with the batting; three games is ample).
        'games: for seed in 3..6 {
        let mut game = Game::new(seed, true);
        loop {
            let Some(step) = game.step_pitch() else { break };
            // The manager may have sent a pinch runner before the pitch.
            let going = |runner| step.facts.iter().find_map(|f| match f {
                bb_rules::Input::BaseLeft { agent, t, .. } if *agent == runner && *t < 0.0 => Some(*t),
                _ => None,
            });
            let bytes = encode(&step, &game.st, &game.rosters);
            let timeline = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
            let t_c = step.record.contact_state.map(|c| c.0);
            for (id, standing) in step.viz.standing.iter().filter(|(id, _)| id & 0x80 == 0 && *id != step.batter) {
                let knots: Vec<(f64, bb_math::Vec3)> = timeline
                    .actors()
                    .unwrap()
                    .iter()
                    .find(|a| a.agent() == *id)
                    .unwrap()
                    .root()
                    .unwrap()
                    .iter()
                    .map(|k| (k.t() as f64, bb_math::Vec3::new(k.p().x() as f64, k.p().y() as f64, k.p().z() as f64)))
                    .collect();
                assert!(knots.windows(2).all(|w| w[1].0 > w[0].0), "play {}: knots out of order", step.play);
                // He stands at his lead until after the pitcher has committed to the plate, or,
                // going with the pitch, until the pitcher's first move.
                let base = step.viz.delivery.leads.iter().find(|(r, _)| r == id).unwrap().1;
                assert!((knots[0].1 - crate::play::base_pos(base as u8)).norm() < 1e-3);
                assert!((knots[0].0 - step.viz.delivery.set.unwrap()).abs() < 1e-5);
                let knots = &knots[1..];
                let first_move = knots.windows(2).find(|w| (w[1].1 - w[0].1).norm() > 1e-6).map(|w| w[0].0);
                assert!((knots[0].1 - *standing).norm() < 1e-3, "play {}: the track starts off his lead", step.play);

                let earliest = if going(*id).is_some() {
                    // The pitcher's first move and the runner's timing of it vary from pitch to
                    // pitch (`live::steal_starts`), each within its truncated spread.
                    step.viz.delivery.first_move - 1e-6
                } else {
                    -sh.commit_s + 0.1
                };
                assert!(first_move.is_some_and(|t| t >= earliest), "play {}: he moved at {first_move:?} s", step.play);
                if going(*id).is_some() {
                    // A delayed break or slow starter may still be accelerating.
                    let start = going(*id).unwrap();
                    assert!((first_move.unwrap() - start).abs() < 1e-4, "play {}: first move {first_move:?} vs {start}", step.play);
                    let speed = game.runner_speed.speed(*id);
                    let tau = game.runner_speed.tau(*id);
                    let t_plate = step.pitch_flight.last().t.min(t_c.unwrap_or(f64::INFINITY));
                    let expected = bb_agents::running::ShuffleParams { steal_go_s: start, ..sh }.go_at(t_plate - 0.05, speed, tau).1;
                    let fast = knots.windows(2).filter(|w| w[1].0 <= t_plate + 1e-4).any(|w| (w[1].1 - w[0].1).norm() / (w[1].0 - w[0].0) >= expected - 0.05);
                    assert!(fast, "play {}: going with the pitch, he never ran", step.play);
                    goes += 1;
                    continue;
                }
                // Never faster than a shuffle before contact, or on a pitch not hit at all (a
                // third of a runner's top speed, 8.2 m/s), until the umpire's call of a base
                // awarded to him (a walk), after which he jogs to it.
                let walked = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::RunnerAdvanced { runner, .. } if runner == id));
                let award_call = if walked && t_c.is_none() { step.pitch_flight.last().t + UMPIRE_SIGNAL_S } else { f64::INFINITY };
                let until = t_c.unwrap_or(f64::INFINITY).min(award_call);
                for w in knots.windows(2).filter(|w| w[1].0 <= until + 1e-4) {
                    let v = (w[1].1 - w[0].1).norm() / (w[1].0 - w[0].0);
                    assert!(v <= sh.speed_mps + 0.05, "play {} runner {id:#x}: {v:.2} m/s at {:.2} s", step.play, w[0].0);
                }
                let gone = knots.iter().filter(|k| k.0 <= award_call).map(|k| (k.1 - *standing).norm()).fold(0.0, f64::max);
                if t_c.is_none() {
                    // Off his lead and, unless a base was awarded, back to it.
                    assert!(gone > 1.5 && gone < 4.0, "play {}: {gone:.2} m off his lead on a pitch not hit", step.play);
                    if !walked {
                        assert!((knots.last().unwrap().1 - *standing).norm() < 1e-3, "play {}: he did not go back to his lead", step.play);
                    }
                    takes += 1;
                } else {
                    hits += 1;
                }
            }
            if takes > 40 && hits > 15 {
                break 'games;
            }
        }
        }
        assert!(takes > 40 && hits > 15, "{takes} takes, {hits} hits ({goes} going with the pitch)");
    }

    // A walk or a hit batter with runners on: the batter and the forced runners go 0.4 s after
    // the umpire's call, as before runners took their own takes. A runner who is not forced
    // walks back to his lead, and nobody waits for that (review 2026-11-30 P3-1).
    #[test]
    fn a_walk_with_runners_on_is_not_held_up_by_the_unforced_runners_walk_back() {
        let mut checked = 0;
        for seed in [4u64, 5, 2] {
            let mut game = Game::new(seed, true);
            while let Some(step) = game.step_pitch() {
                let awarded = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::RunnerAdvanced { runner, cause: bb_rules::AdvanceCause::Walk | bb_rules::AdvanceCause::HitByPitch, .. } if *runner == step.batter));
                let runners_on = step.viz.standing.iter().filter(|(id, _)| id & 0x80 == 0 && *id != step.batter).count();
                if !awarded || runners_on == 0 {
                    continue;
                }
                let bytes = encode(&step, &game.st, &game.rosters);
                let timeline = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
                let knots: Vec<(f64, bb_math::Vec3)> = timeline
                    .actors()
                    .unwrap()
                    .iter()
                    .find(|a| a.agent() == step.batter)
                    .unwrap()
                    .root()
                    .unwrap()
                    .iter()
                    .map(|k| (k.t() as f64, bb_math::Vec3::new(k.p().x() as f64, k.p().y() as f64, k.p().z() as f64)))
                    .collect();
                let first_move = knots.windows(2).find(|w| (w[1].1 - w[0].1).norm() > 1e-6).map(|w| w[0].0).expect("the batter goes to first");
                let t_call = step.pitch_flight.last().t + UMPIRE_SIGNAL_S;
                assert!((first_move - (t_call + AWARD_REACTION_S)).abs() < 1e-3, "seed {seed} play {}: he went at {first_move:.2} s, the call is at {t_call:.2} s", step.play);
                checked += 1;
            }
        }
        assert!(checked >= 3, "only {checked} walks with runners on");
    }
}
