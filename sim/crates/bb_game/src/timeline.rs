//! PlayTimeline encoding (data-formats §5): what a client needs to play back one pitch.
//! Encodes the ball and actor root tracks, markers, telemetry, and the view state after
//! the play.
//!
//! When the game records visualization data (`Game::new(seed, true)`), the ball track after
//! contact is the **realized** ball (fielded, held, thrown) and every fielder and runner has a
//! root track. Without it, only the batted ball's free path is known and there are no actors.

use bb_math::Vec3;
use bb_physics::ground::Segment;
use bb_rules::{Half, RulesState};
use bb_schema::tl::{self, BallKnot, BallMode, MarkerKind};
use bb_schema::{Vec3f, ss};
use flatbuffers::FlatBufferBuilder;

use crate::game::PitchStep;
mod running;
use running::{actor_tracks, view_state};
pub use running::encode_pickoff;

/// Finish the recorded slide with the same deceleration as the live pivot.
fn finish_slide_at_second(track: &mut Vec<(f64, Vec3)>, slide: crate::live::PivotSlide) {
    // A force can fall between recording samples.
    track.retain(|(t, _)| (*t as f32) < slide.at as f32);
    track.push((slide.at, slide.from));
    let remaining = crate::play::base_pos(2) - slide.from;
    for i in 1..=6 {
        let u = f64::from(i) / 6.0;
        let t = slide.at + (slide.end - slide.at) * u;
        track.push((t, slide.from + remaining * (u * (4.0 - u) / 3.0)));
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
/// The pace of a man jogging to a base given to him on ball four or a hit batter, m/s [E]: he
/// is in no hurry, about 27 m in 9 s. Six metres a second is most of the way to a sprint, and
/// it read as one (owner, 2026-12-20). Presentation only.
pub const AWARD_TROT_MPS: f64 = 3.5;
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
    // Where the pitch's own flight ends: at the bat, or where it gets away from the catcher.
    let t_cut = t_contact.or(step.viz.loose.as_ref().map(|l| l.ball[0].0));
    {
        let knots: Vec<BallKnot> = step
            .pitch_flight
            .knots
            .iter()
            .filter(|k| t_cut.is_none_or(|tc| k.t <= tc))
            .map(|k| BallKnot::new(k.t as f32, &v3f(k.s.r), &v3f(k.s.v)))
            .collect();
        // End the pitch exactly at contact, so the batted ball starts where the pitch stops.
        let mut knots = knots;
        if let Some(tc) = t_cut {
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
                    while t < *t_stop && ks.len() < crate::live::MAX_TRACK_SAMPLES {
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

    // Prepend the approach to the primary lead after constructing
    // the live tracks, so both use the same spot.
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
    running::setup(&step.viz, &mut tracks);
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
    let home_run = step.rules_events.iter().any(|e| {
        matches!(
            e,
            bb_rules::Event::PlateAppearanceEnded {
                result: bb_rules::PaResult::HomeRun,
                ..
            }
        )
    });
    // On ball four or a hit batter nobody moves until the umpire's call: it comes when the
    // catcher has the ball (the pitch's end), reaches the players after the signal latency
    // (rules-spec §1.3), and they take a moment to react (drop the bat, look, go).
    // (A home run or a ball out of play is already over by `t_end`: they go 0.4 s after.)
    let t_call = step.pitch_flight.last().t + UMPIRE_SIGNAL_S;
    let t_after = if step.batted.is_none() { t_pitch_end } else { t_end } + 0.4;
    // (runner, the base he had, his jog)
    let mut jogs: Vec<(u16, u8, running::Jog)> = Vec::new();
    for e in &step.rules_events {
        let bb_rules::Event::RunnerAdvanced { runner, from, to, cause } = e else { continue };
        if matches!(
            cause,
            bb_rules::AdvanceCause::OnPlay
                | bb_rules::AdvanceCause::Steal
                | bb_rules::AdvanceCause::FieldersChoice
                | bb_rules::AdvanceCause::WildPitch
                | bb_rules::AdvanceCause::PassedBall
        ) || to <= from
        {
            continue;
        }
        // After a throw that got away in play he ran there himself.
        if step
            .viz
            .contests
            .iter()
            .any(|c| c.onward.iter().any(|o| o.0 == *runner))
        {
            continue;
        }
        let (t_jog, pace) = match cause {
            bb_rules::AdvanceCause::Walk | bb_rules::AdvanceCause::HitByPitch => {
                (t_after.max(t_call + AWARD_REACTION_S), AWARD_TROT_MPS)
            }
            _ => (t_after, if home_run { HR_TROT_MPS } else { JOG_MPS }),
        };
        let Some((_, track)) = tracks.iter_mut().find(|(id, _)| id == runner) else { continue };
        let live = track.last().unwrap().0;
        running::award_jog(track, *from, *to, t_jog, pace);
        let first = track.partition_point(|k| k.0 <= live).saturating_sub(1);
        jogs.push((*runner, *from, running::Jog { first, to: *to }));
    }
    // From the man farthest on back: nobody passes the man ahead of him.
    jogs.sort_by_key(|j| core::cmp::Reverse(j.1));
    let track_of: Vec<usize> = jogs
        .iter()
        .map(|j| tracks.iter().position(|(id, _)| *id == j.0).unwrap())
        .collect();
    for (i, (_, _, jog)) in jogs.iter().enumerate() {
        let mut track = std::mem::take(&mut tracks[track_of[i]].1);
        if let Some(j) = i.checked_sub(1) {
            running::trot_behind((&tracks[track_of[j]].1, &jogs[j].2), &mut track, jog);
        }
        t_end = t_end.max(track.last().unwrap().0);
        tracks[track_of[i]].1 = track;
    }
    // A dive the play ended during (the deciding fact can come on the dive's own tick): the
    // diver finishes his lunge to where his body lands and lies there until he is up, and
    // the clip lasts until then. Presentation only, like the jogs above.
    for &(t, id, _, land) in &step.viz.dives {
        let up = t + crate::live::DIVE_GETUP_S;
        let Some((_, track)) = tracks.iter_mut().find(|(a, _)| *a == id) else { continue };
        let (last, last_p) = *track.last().unwrap();
        if last < up {
            let rest = if last < t + crate::live::DIVE_LUNGE_S {
                track.push((t + crate::live::DIVE_LUNGE_S, land));
                land
            } else {
                last_p
            };
            track.push((up, rest));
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
    if let Some(slide) = step.viz.pivot_slide
        && let Some((_, track)) = tracks.iter_mut().find(|(id, _)| *id == slide.runner)
    {
        finish_slide_at_second(track, slide);
        t_end = t_end.max(slide.end);
    }
    // The play is not over for a viewer until the umpire has signalled its last out.
    t_end = step.calls.iter().map(|c| c.t_call()).fold(t_end, f64::max);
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
    // The hitter starts for first while his swing is still finishing (`live::BATTER_START`
    // after contact; the follow-through lasts about 0.34 s). The bat is in his hands, so from
    // then on it goes with him: each sample moves as far as he has gone from his spot in the
    // box (owner, 2026-12-20). His position between the track's knots is read as a viewer
    // reads it, on a straight line, so the bat stays in the hands that are drawn. Presentation
    // only: contact is over before he moves, and nothing here feeds back into the game.
    let batter_track = tracks
        .iter()
        .find(|(id, _)| *id == step.batter)
        .map(|(_, v)| v.as_slice())
        .unwrap_or(&[]);
    let gone_from_box = |t: f64| -> Option<Vec3> {
        let at = batter_spot?;
        let i = batter_track.partition_point(|k| k.0 <= t);
        let pos = match (
            i.checked_sub(1).map(|j| batter_track[j]),
            batter_track.get(i),
        ) {
            (Some(a), Some(b)) if b.0 > a.0 => a.1 + (b.1 - a.1) * ((t - a.0) / (b.0 - a.0)),
            (Some(a), _) => a.1,
            (None, _) => return None,
        };
        let gone = pos - at;
        (gone.norm() > 0.0).then_some(gone)
    };
    let batter_attrs = step.viz.batter_attrs.as_ref();
    if let (Some(at), Some(ba)) = (batter_spot, batter_attrs) {
        use bb_agents::swing::{
            PRE_SWING_LOAD_S, SwingTemplate, TAKE_HOLD_END_S, TAKE_RETURN_S, default_launch_target,
            load_bat_pose, load_bat_state, spherical_axis_omega,
        };
        let def_launch = default_launch_target(ba, at);
        let side = SwingTemplate::side(ba.bats);
        if let Some(bunt) = &rec.bunt {
            // He holds the bat as in the load until he turns; then the bunt itself moves it.
            use bb_physics::contact::BatPose;
            // If he stays in the box he then takes it back to his stance.
            let stays = batter_track
                .last()
                .is_none_or(|k| gone_from_box(k.0).is_none());
            let t1 = if stays {
                bunt.goes_home()[1]
            } else {
                bunt.t_end()
            };
            let t0 = bunt.kind.turns_at().min(0.0);
            let n = ((t1 - t0) / BAT_SAMPLE_DT_S).ceil() as usize;
            bat_samples.extend((0..=n).map(|i| {
                let t = (t0 + i as f64 * BAT_SAMPLE_DT_S).min(t1);
                let k = if stays {
                    bunt.at_and_home(t)
                } else {
                    bunt.at(t)
                };
                let knob = gone_from_box(t).map_or(k.knob, |gone| k.knob + gone);
                tl::BatSample::new(t as f32, &v3f(knob), &quat_from_x(k.axis))
            }));
        } else if let Some(sw) = &rec.swing {
            use bb_physics::contact::BatPose;
            let t0 = sw.t_start();
            let t1 = match sw.t_brake {
                Some(tb) => (tb + sw.brake_s).min(sw.t_end()),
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
                let knob = gone_from_box(t).map_or(knob, |gone| knob + gone);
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
    // Runners' slides into the base ahead (agent-models §6.2, "Coming into a base";
    // data-formats §5.4): he leaves his feet (p = where he is then); `base` is the bag.
    for s in &step.viz.runner_slides {
        let pv = v3f(s.from);
        marks.push(tl::Marker::create(
            &mut fbb,
            &tl::MarkerArgs {
                t: s.t_leave as f32,
                kind: MarkerKind::SlideStart,
                agent: s.agent,
                base: s.base,
                p: Some(&pv),
                margin_s: 0.0,
            },
        ));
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
    let foul = step.rules_events.iter().any(|e| {
        matches!(
            e,
            bb_rules::Event::PitchResult {
                call: bb_rules::PitchCall::Foul | bb_rules::PitchCall::FoulBunt,
                ..
            }
        )
    });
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
    running::signals(&mut fbb, &mut marks, &step.viz, &step.viz.contests);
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
    let view = view_state(&mut fbb, st);
    for c in &step.viz.contests {
        if c.tagged() {
            t_end = t_end.max(c.t_tag + 0.25);
        }
    }
    let duration = beyond.map_or(t_end, |tr| t_end.max(tr.last().t)) as f32;
    let mut text = crate::describe::describe_credited(
        rec.call,
        rec.batted.map(|b| b.1.to_degrees()),
        &step.rules_events,
        &step.facts,
        Some(rosters),
        step.scorer_ruling,
        step.credits.as_ref(),
    );
    if let Some(l) = step
        .viz
        .loose
        .as_ref()
        .filter(|_| !step.viz.contests.is_empty())
    {
        text.push_str(match l.charged() {
            bb_rules::Loose::WildPitch => ", wild pitch",
            bb_rules::Loose::PassedBall => ", passed ball",
        });
    }
    for c in &step.viz.contests {
        if c.uncaught_third {
            if c.throwing_error() {
                text.push_str(&format!(
                    ", throwing error{}",
                    crate::credits::by(c.thrower, rosters)
                ));
            }
            continue;
        }
        let base = match c.base {
            2 => "second",
            3 => "third",
            _ => "home",
        };
        let result = if c.choice { "defensive indifference at" }
            else if c.t_tag < c.t_touch { if c.loose { "out at" } else { "caught stealing" } }
            else if step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::RunnerAdvanced { runner, cause: bb_rules::AdvanceCause::Steal, .. } if *runner == c.runner)) { "stole" }
            else { "advanced to" };
        if c.loose && c.base == 4 && c.t_touch <= c.t_tag {
            text.push_str(", scored");
        } else {
            text.push_str(&format!(", {result} {base}"));
        }
        if c.throwing_error() {
            text.push_str(&format!(
                ", throwing error{}",
                crate::credits::by(c.thrower, rosters)
            ));
        }
    }
    if step.viz.lost_in_sun.is_some() {
        text.push_str(", lost in the sun");
    }
    let summary = fbb.create_string(&text);
    // The sign is available at the decision tick. Both codes use 1 stop,
    // 2 go, leaving zero for absent information in older timelines. The first-base coach's
    // sign has a row of its own: 3 round the bag, 4 go for second, no choice yet. The
    // batter-runner's choice at the bag is the next row, with no sign.
    let beliefs = if step.viz.home_decisions.is_empty() && step.viz.first_sign.is_none() {
        None
    } else {
        let mut decisions: Vec<_> = step.viz.home_decisions.iter().map(|d| {
            tl::RunnerDecision::create(&mut fbb, &tl::RunnerDecisionArgs {
                agent: d.runner, t: d.advice.available_at as f32, option: 1 + u8::from(d.go),
                margin_s: d.margin_s as f32,
                coach_signal: 1 + u8::from(d.advice.go),
            })
        }).collect();
        if let Some(s) = step.viz.first_sign {
            let sign = tl::RunnerDecisionArgs {
                agent: s.runner,
                t: s.at as f32,
                coach_signal: 3 + u8::from(s.go),
                ..Default::default()
            };
            decisions.push(tl::RunnerDecision::create(&mut fbb, &sign));
            if let Some((t, go, margin_s)) = s.choice {
                let choice = tl::RunnerDecisionArgs {
                    agent: s.runner,
                    t: t as f32,
                    option: 1 + u8::from(go),
                    margin_s: margin_s as f32,
                    ..Default::default()
                };
                decisions.push(tl::RunnerDecision::create(&mut fbb, &choice));
            }
        }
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

    // Throws after a tag are rare: one or two in 240 games, about one in ten games with these slow
    // runners, and which games have one changes. Check every one in twelve games, going on until
    // there is one.
    #[test]
    fn throws_after_tags_wait_for_the_exchange() {
        let mut throws = 0;
        for seed in 0..80 {
            if seed >= 12 && throws > 0 {
                break;
            }
            let mut game = Game::new(seed, true).with_runner_speed(|_| 6.6);
            while let Some(step) = game.step_pitch() {
                throws += check_throws_after_tags(&game, &step);
            }
        }
        assert!(throws > 0, "no throws after a tag");
    }

    fn check_throws_after_tags(game: &Game, step: &PitchStep) -> usize {
        use bb_rules::{Input, ReleaseKind};
        let mut checked = 0;
        let mut tag = None;
        for fact in &step.facts {
            match *fact {
                Input::GloveSecured { .. } => tag = None,
                // Tagging a forced runner can be scored as a force. The glove
                // contact identifies the start of the exchange in either case.
                Input::TagContact {
                    t,
                    fielder,
                    holding_ball: true,
                    ..
                } => tag = Some((t, fielder)),
                Input::BallReleasedFromGlove {
                    t,
                    fielder,
                    kind: ReleaseKind::Throw,
                    ..
                } => {
                    let Some((contact, by)) = tag.take() else {
                        continue;
                    };
                    assert_eq!(by, fielder);
                    // Even an underhand flip takes a throwing motion (0.35 s
                    // for the standard roster, agent-models §5.5).
                    assert!(
                        t - contact >= 0.25,
                        "tag at {contact}, throw at {t} on pitch {}",
                        step.play
                    );
                    let bytes = encode(step, &game.st, &game.rosters);
                    let timeline = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
                    assert!(
                        timeline
                            .markers()
                            .unwrap()
                            .iter()
                            .any(|m| m.kind() == MarkerKind::ThrowRelease
                                && m.agent() == by
                                && m.t() == t as f32)
                    );
                    checked += 1;
                }
                _ => {}
            }
        }
        checked
    }

    #[test]
    fn close_forces_finish_the_slide_without_another_touch() {
        use bb_rules::{Event, Input, OutKind};
        let mut count = 0;
        // Faster legs bring more runners into the slide window during a feed.
        // At least five games, then on to the first close force (about one in two games).
        for seed in 0..40 {
            if seed >= 5 && count > 0 {
                break;
            }
            let mut game = Game::new(seed, true).with_runner_speed(|_| 9.6);
            let mut plain = Game::new(seed, false).with_runner_speed(|_| 9.6);
            while let Some(step) = game.step_pitch() {
                let other = plain.step_pitch().unwrap();
                assert_eq!(step.facts, other.facts);
                let Some(slide) = step.viz.pivot_slide else {
                    continue;
                };
                count += 1;
                let runner = slide.runner;
                if let Some(&(release, _)) = step.viz.released.iter().find(|&&(t, id)| {
                    id == slide.fielder && t >= slide.at
                }) && let Some(&(_, receiver)) = step.viz.secured.iter().find(|&&(t, _)| t > release)
                    && receiver & 127 == 3
                {
                    assert!(release >= slide.at + bb_agents::throwing::PIVOT_SLIDE_DELAY_S);
                }
                let call = step.calls.iter().find(|c| c.runner == runner).unwrap();
                assert_eq!((call.base, call.t_out, call.at), (2, slide.at, slide.from));
                assert!(step.rules_events.iter().any(|e| matches!(e,
                    Event::RunnerOut { runner: id, base: 2, kind: OutKind::Force } if *id == runner)));
                assert!(step.facts.iter().any(|f| matches!(f,
                    Input::BaseTouched { t, agent, base: 2, holding_ball: true }
                    if *agent == slide.fielder && *t == slide.at)));
                assert!(!step.facts.iter().any(|f| matches!(f,
                    Input::BaseTouched { agent, base: 2, .. } if *agent == runner)));
                let bytes = encode(&step, &game.st, &game.rosters);
                let timeline = flatbuffers::root::<tl::PlayTimeline>(&bytes).unwrap();
                let actor = timeline.actors().unwrap().iter().find(|a| a.agent() == runner).unwrap();
                let track: Vec<_> = actor.root().unwrap().iter().map(|k| {
                    (k.t() as f64, Vec3::new(k.p().x() as f64, k.p().y() as f64, k.p().z() as f64))
                }).collect();
                assert!(track.windows(2).all(|w| w[0].0 < w[1].0));
                assert!((at(&track, slide.at) - slide.from).norm() < 0.001);
                assert!((at(&track, slide.end) - crate::play::base_pos(2)).norm() < 0.001);
                assert!(timeline.duration_s() >= slide.end as f32);
            }
            assert!(plain.step_pitch().is_none());
        }
        assert!(count > 0, "no close forces in the sample");
    }

    #[test]
    fn covering_infielder_breaks_the_same_on_contact_and_a_miss() {
        let mut checked = 0;
        // Runners who go on a ball that is hit, with an early cover, are rare: play on
        // until there are three.
        for seed in 0..60 {
            if checked >= 3 {
                break;
            }
            let mut game = Game::new(seed, true);
            while game.st.inning <= 2 {
                let Some(hit) = game.step_pitch() else { break };
                let Some((contact, _)) = hit.record.contact_state else {
                    continue;
                };
                // Runners sent with the pitch leave their bases before contact. Replay
                // each such pitch with a wild swing to see who covers on a miss.
                if !hit
                    .facts
                    .iter()
                    .any(|f| matches!(f, bb_rules::Input::BaseLeft { t, .. } if *t < contact))
                {
                    continue;
                }
                let mut other = Game::new(seed, true);
                for _ in 0..hit.play {
                    other.step_pitch().unwrap();
                }
                let miss = other
                    .map_matchups(|m| m.knobs.swing_miss *= 1000.0)
                    .step_pitch()
                    .unwrap();
                if miss.record.contact_state.is_some() {
                    continue;
                }
                for c in miss.viz.contests.iter().filter(|c| c.cover != 0) {
                    // A late jump can leave the cover man standing through release.
                    let b = &miss
                        .viz
                        .actors
                        .iter()
                        .find(|a| a.0 == c.cover)
                        .expect("cover on miss")
                        .1;
                    if b[0].0 >= 0.0 {
                        continue;
                    }
                    let a = &hit
                        .viz
                        .actors
                        .iter()
                        .find(|a| a.0 == c.cover)
                        .expect("cover on contact")
                        .1;
                    assert!(a[0].0 < 0.0 && at(a, 0.0) != a[0].1);
                    assert_eq!(
                        a.iter().take_while(|k| k.0 < contact).collect::<Vec<_>>(),
                        b.iter().take_while(|k| k.0 < contact).collect::<Vec<_>>()
                    );
                    assert!((at(a, contact) - at(b, contact)).norm() < 0.005);
                    checked += 1;
                }
            }
        }
        assert!(
            checked >= 3,
            "too few early breaks to cover a steal on contact: {checked}"
        );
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
                for _ in 0..play {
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
                    assert!(track[0].0 >= a.viz.delivery.commit && track[0].0 < 0.0 && track[0].0 == other[0].0, "play {play}: tracks start at {} and {}", track[0].0, other[0].0);
                    // He starts where he stood before the pitch (his chosen primary lead).
                    let standing = a.viz.standing.iter().find(|(x, _)| x == id).expect("the runner stands before the pitch").1;
                    assert!((track[0].1 - standing).norm() < 1e-9, "seed {seed} play {play} runner {id:#x}: first knot {:?} is not where he stood {standing:?}", track[0].1);
                    // Every knot before contact is the same knot in both.
                    let before: Vec<_> = track.iter().filter(|k| k.0 < t_c).collect();
                    let other_before: Vec<_> = other.iter().filter(|k| k.0 < t_c).collect();
                    assert_eq!(before, other_before, "seed {seed} play {play} runner {id:#x}: the knots before contact differ");
                    // And as the client samples them: the hit track's last segment ends on the
                    // contact knot, the other's on the next 0.02 s knot, so straight lines
                    // across the shuffle's curve or the 1B lead-offset blend corner (10 m off
                    // first, 0.375 slope change over a 0.02 s step at ~7 m/s) may differ by a
                    // chord's sag (up to ~3 mm at the corner), no more.
                    let mut t = track[0].0 - 0.5;
                    while t <= t_c {
                        let (p, q) = (at(track, t), at(other, t));
                        assert!((p - q).norm() < 4e-3, "seed {seed} play {play} runner {id:#x} at {t:.2} s: {p:?} hit, {q:?} not");
                        t += 0.01;
                    }
                    checked += 1;
                }
            }
        }
        assert!(checked >= 3, "only {checked} runners compared");
    }

    /// When the pitch got away from the catcher: from there on a runner can run (#491).
    fn got_away_at(step: &crate::game::PitchStep) -> f64 {
        step.facts
            .iter()
            .find_map(|f| match f {
                bb_rules::Input::PitchGotAway { t, .. } => Some(*t),
                _ => None,
            })
            .unwrap_or(f64::INFINITY)
    }

    // A runner's lead is a shuffle, never a run, before the ball is hit (owner's play 78: "he
    // must scoot realistically and not break for home"), and it shows on every pitch: on a
    // pitch that is not hit he stops and goes back to his lead. Runners sent on the pitch
    // have their own start, including delayed breaks (agent-models §6.1).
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
                let delivery = step.viz.delivery;
                let base = delivery.runners.iter().position(|b| *b == Some(*id)).unwrap()+1;
                assert!((knots[0].1 - crate::play::base_pos(base as u8)).norm() < 1e-3);
                assert!(knots[1].0 > delivery.set.unwrap() && knots[1].1 == knots[0].1);
                assert!((knots[2].1 - *standing).norm() < 1e-3);
                let knots = &knots[2..];
                let first_move = knots.windows(2).find(|w| (w[1].1-w[0].1).norm()>1e-6).unwrap()[0].0;
                // A second BaseLeft at contact belongs to live play. Only the
                // pitch's initial BaseLeft facts are attempted breaks.
                let mut breaks = step.facts.iter().skip(1).take_while(|f| matches!(f, bb_rules::Input::BaseLeft { .. }));
                if let Some(t) = breaks.find_map(|f| match f {
                    bb_rules::Input::BaseLeft { agent, t, .. } if agent == id => Some(*t),
                    _ => None,
                }) {
                    if t >= 0.0 { continue; } // delayed break
                    // Only a man who steals third is on his way before the pitcher commits:
                    // his walking lead (`bb_agents::running::WALKING_LEAD_MPS2`).
                    assert!(base == 2 || first_move >= delivery.commit - 1e-6);
                    // Going, he is at a run by the time the pitch reaches the plate.
                    let t_plate = step.pitch_flight.last().t.min(t_c.unwrap_or(f64::INFINITY));
                    let fast = knots.windows(2).filter(|w| w[1].0 <= t_plate + 1e-4).any(|w| (w[1].1 - w[0].1).norm() / (w[1].0 - w[0].0) > 2.0 * sh.speed_mps);
                    assert!(fast, "play {}: going with the pitch, he never ran", step.play);
                    goes += 1;
                    continue;
                }
                assert!(first_move >= delivery.commit - 1e-6);
                // Never faster than a shuffle before contact, or on a pitch not hit at all (a
                // third of a runner's top speed, 8.2 m/s), until the umpire's call of a base
                // awarded to him (a walk), after which he jogs to it.
                let walked = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::RunnerAdvanced { runner, .. } if runner == id));
                let award_call = got_away_at(&step).min(if walked && t_c.is_none() { step.pitch_flight.last().t + UMPIRE_SIGNAL_S } else { f64::INFINITY });
                let until = t_c.unwrap_or(f64::INFINITY).min(award_call);
                for w in knots.windows(2).filter(|w| w[1].0 <= until + 1e-4) {
                    // Two knots can be a microsecond apart, where the stored places round off.
                    let (moved, dt) = ((w[1].1 - w[0].1).norm(), w[1].0 - w[0].0);
                    let most = (sh.speed_mps + 0.05) * dt + 1e-5;
                    assert!(
                        moved <= most,
                        "play {} runner {id:#x}: {moved:.3} m in {dt:.3} s at {:.2} s",
                        step.play,
                        w[0].0
                    );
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
                let runners_on = step
                    .viz
                    .standing
                    .iter()
                    .filter(|(id, _)| id & 0x80 == 0 && *id != step.batter)
                    .count();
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
                let first_move = knots
                    .windows(2)
                    .find(|w| (w[1].1 - w[0].1).norm() > 1e-6)
                    .map(|w| w[0].0)
                    .expect("the batter goes to first");
                let t_call = step.pitch_flight.last().t + UMPIRE_SIGNAL_S;
                assert!(
                    (first_move - (t_call + AWARD_REACTION_S)).abs() < 1e-3,
                    "seed {seed} play {}: he went at {first_move:.2} s, the call is at {t_call:.2} s",
                    step.play
                );
                checked += 1;
            }
        }
        assert!(checked >= 3, "only {checked} walks with runners on");
    }

    // A man rounding a base at full speed as his home run leaves keeps running, wherever the
    // ball finds him just before or just after the bag.
    #[test]
    fn a_man_rounding_a_base_as_his_home_run_leaves_keeps_running() {
        const BASE_L: f64 = 27.432;
        for base in 1u8..=2 {
            let bag = crate::play::base_pos(base);
            let next = crate::live::path_pos(base as f64 * BASE_L + 1.0) - bag;
            let before = bag - crate::live::path_pos(base as f64 * BASE_L - 1.0);
            // The path he rounds on crosses the bag halfway between the line he came on and
            // the next one (`RoundPath`); a tight turn crosses it nearer the line he came on.
            for turned in [0.35, 0.5, 0.65] {
                let way = before * (1.0 - turned) + next * turned;
                let way = way * (1.0 / way.norm());
                for past_cm in -30..=60 {
                    let at = |t: f64| bag + way * (0.01 * past_cm as f64 + 7.0 * (t - 5.0));
                    let mut track: Vec<(f64, bb_math::Vec3)> = (0..=10)
                        .map(|k| 4.0 + 0.1 * k as f64)
                        .map(|t| (t, at(t)))
                        .collect();
                    running::award_jog(&mut track, 0, 4, 5.4, 4.8);
                    let end = track.last().unwrap().0 - 2.5;
                    for w in track.windows(2).filter(|w| w[1].0 < end) {
                        let v = (w[1].1 - w[0].1).norm() / (w[1].0 - w[0].0);
                        assert!(
                            v > 2.0,
                            "base {base}, turned {turned}, {past_cm} cm past: down to {v:.2} m/s at {:.2} s",
                            w[1].0
                        );
                    }
                }
            }
        }
    }

    // The hitter is at a run when his home run leaves, and the runner ahead of him starts from
    // rest on first. He may not pass him (OBR 5.09(b)(9)): he slows down behind him.
    #[test]
    fn nobody_passes_the_man_ahead_of_him_on_a_home_run_trot() {
        const BASE_L: f64 = 27.432;
        for (short, speed) in [(2.0, 0.5), (3.0, 3.0), (6.0, 6.0), (12.0, 8.0), (25.0, 8.0)] {
            let run = |s: f64, v: f64, from: u8, start: f64| {
                let mut track: Vec<(f64, bb_math::Vec3)> = (0..=10)
                    .map(|k| 0.1 * k as f64)
                    .map(|t| (4.0 + t, crate::live::path_pos(s + v * (t - 1.0))))
                    .collect();
                running::award_jog(&mut track, from, 4, start, 4.8);
                (track, running::Jog { first: 10, to: 4 })
            };
            let (ahead, his) = run(BASE_L, 0.0, 1, 5.4);
            let (alone, jog) = run(BASE_L - short, speed, 0, 5.4);
            let mut track = alone.clone();
            running::trot_behind((&ahead, &his), &mut track, &jog);
            let label = format!("{short} m short at {speed} m/s");
            if short > 20.0 {
                assert_eq!(
                    track, alone,
                    "{label}: he has room, and his trot is as before"
                );
            }
            let left = |track: &[(f64, bb_math::Vec3)], t: f64| -> f64 {
                track
                    .windows(2)
                    .filter(|w| w[1].0 > t)
                    .map(|w| {
                        let whole = (w[1].1 - w[0].1).norm();
                        whole * ((w[1].0 - t) / (w[1].0 - w[0].0)).min(1.0)
                    })
                    .sum()
            };
            let home = ahead.last().unwrap().0;
            for k in 0.. {
                let t = 5.0 + 0.1 * k as f64;
                if t >= home {
                    break;
                }
                let gap = left(&track, t) - left(&ahead, t);
                assert!(gap > 0.9, "{label}: {gap:.2} m behind him at {t:.1} s");
            }
            for w in track.windows(2) {
                assert!(w[1].0 > w[0].0, "{label}: his knots are in order");
            }
            for base in 1..=4 {
                let bag = crate::play::base_pos(base % 4);
                assert!(
                    track.iter().any(|k| (k.1 - bag).norm() < 0.05),
                    "{label}: he touches base {base}"
                );
            }
        }
    }

    // A hitter running when his fly ball leaves the park goes on into his trot. He does not
    // stop dead as it clears the fence, stand, and start again (found 2026-12-20: seed 17
    // play 146 and seed 3 play 232 went from a run to standing in one step).
    #[test]
    fn a_hitter_running_when_his_home_run_leaves_eases_into_his_trot_without_stopping() {
        let mut checked = 0;
        for seed in 0u64..24 {
            let mut game = Game::new(seed, true);
            while let Some(step) = game.step_pitch() {
                let gone = step.rules_events.iter().any(|e| {
                    matches!(
                        e,
                        bb_rules::Event::BallDead {
                            reason: bb_rules::DeadBall::HomeRun
                        }
                    )
                });
                if !gone {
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
                    .map(|k| {
                        (
                            k.t() as f64,
                            bb_math::Vec3::new(
                                k.p().x() as f64,
                                k.p().y() as f64,
                                k.p().z() as f64,
                            ),
                        )
                    })
                    .collect();
                let speeds: Vec<(f64, f64)> = knots
                    .windows(2)
                    .map(|w| (w[1].0, (w[1].1 - w[0].1).norm() / (w[1].0 - w[0].0)))
                    .collect();
                // From the moment he is running until he brakes for the plate.
                let Some(running) = speeds.iter().position(|s| s.1 > 3.0) else {
                    continue;
                };
                // He may have pulled up at first when the ball leaves (behind a runner tagging
                // up, or on his turn): he is not running then.
                let gone_at = step.facts.iter().rev().find_map(|f| match f {
                    bb_rules::Input::BallTouched { t, .. } => Some(*t),
                    _ => None,
                });
                let held_up = gone_at.is_some_and(|gone| {
                    step.facts.iter().any(|f| matches!(f, bb_rules::Input::BaseTouched { t, agent, .. } if *agent == step.batter && *t < gone))
                        && speeds.iter().rfind(|s| s.0 <= gone + 0.02).is_some_and(|s| {
                            // Pulling up: slow, or a good part slower than half a second before.
                            let before = speeds.iter().rfind(|b| b.0 <= gone - 0.5);
                            s.1 <= 3.0 || before.is_some_and(|b| s.1 < 0.8 * b.1)
                        })
                });
                if held_up {
                    continue;
                }
                // Nor does he run up on a runner who was still on first: he waits behind him.
                let behind = step
                    .rules_events
                    .iter()
                    .any(|e| matches!(e, bb_rules::Event::RunnerAdvanced { from: 1, .. }));
                let braking = knots.last().unwrap().0 - 2.5;
                for &(t, v) in speeds[running..].iter().filter(|s| s.0 < braking) {
                    assert!(
                        behind || v > 2.0,
                        "seed {seed} play {}: the hitter is down to {v:.2} m/s at {t:.2} s",
                        step.play
                    );
                }
                assert!(
                    (knots.last().unwrap().1 - crate::play::base_pos(0)).norm() < 1e-3,
                    "seed {seed} play {}: his trot does not end on the plate",
                    step.play
                );
                checked += 1;
            }
        }
        assert!(checked >= 6, "only {checked} home runs found");
    }

    // A hitter given first base (ball four, hit by the pitch) jogs there: he starts from
    // standing, never goes faster than an easy trot, gathers and loses speed no faster than
    // legs can, and stops on the bag (owner, 2026-12-20: he was sent at 6 m/s from his first
    // step, and it read as a sprint).
    #[test]
    fn a_hitter_given_first_base_eases_into_a_trot_and_stops_on_the_bag() {
        let mut checked = 0;
        for seed in 0u64..12 {
            let mut game = Game::new(seed, true);
            while let Some(step) = game.step_pitch() {
                let awarded = step.rules_events.iter().any(|e| matches!(e, bb_rules::Event::RunnerAdvanced { runner, from: 0, to: 1, cause: bb_rules::AdvanceCause::Walk | bb_rules::AdvanceCause::HitByPitch } if *runner == step.batter));
                if !awarded {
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
                    .map(|k| {
                        (
                            k.t() as f64,
                            bb_math::Vec3::new(
                                k.p().x() as f64,
                                k.p().y() as f64,
                                k.p().z() as f64,
                            ),
                        )
                    })
                    .collect();
                let go = knots
                    .windows(2)
                    .position(|w| (w[1].1 - w[0].1).norm() > 1e-6)
                    .expect("the batter goes to first");
                let speeds: Vec<(f64, f64)> = knots[go..]
                    .windows(2)
                    .map(|w| {
                        (
                            0.5 * (w[0].0 + w[1].0),
                            (w[1].1 - w[0].1).norm() / (w[1].0 - w[0].0),
                        )
                    })
                    .collect();
                let at = |what: &str| format!("seed {seed} play {}: {what}", step.play);
                assert!(
                    speeds[0].1 < 0.5,
                    "{}",
                    at(&format!("his first step is at {:.2} m/s", speeds[0].1))
                );
                assert!(
                    speeds.last().unwrap().1 < 0.5,
                    "{}",
                    at(&format!(
                        "he reaches the bag at {:.2} m/s",
                        speeds.last().unwrap().1
                    ))
                );
                for &(t, v) in &speeds {
                    assert!(
                        v <= AWARD_TROT_MPS + 0.01,
                        "{}",
                        at(&format!("{v:.2} m/s at {t:.2} s"))
                    );
                }
                // (Knots are f32: allow the rounding of two positions 0.1 s apart.)
                for w in speeds.windows(2) {
                    let a = (w[1].1 - w[0].1) / (w[1].0 - w[0].0);
                    assert!(
                        a.abs() <= running::JOG_ACCEL + 0.4,
                        "{}",
                        at(&format!("{a:.1} m/s² at {:.2} s", w[1].0))
                    );
                }
                let first = crate::live::path_pos(27.432);
                assert!(
                    (knots.last().unwrap().1 - first).norm() < 1e-3,
                    "{}",
                    at("he did not stop on first")
                );
                checked += 1;
            }
        }
        assert!(checked >= 6, "only {checked} hitters given first base");
    }

    // The bat is in the hitter's hands, so once he has left the box it goes with him (owner,
    // 2026-12-20). On every ball he hits, each bat sample after contact is the swing's own,
    // moved by as far as he has gone from his spot at that instant: unmoved while he stands,
    // and with him once he runs.
    #[test]
    fn the_bats_finish_goes_with_the_hitter() {
        use bb_physics::contact::BatPose;
        let (mut carried, mut farthest) = (0, 0.0f64);
        for seed in [0u64, 1, 2] {
            let mut game = Game::new(seed, true);
            while let Some(step) = game.step_pitch() {
                let Some(sw) = &step.record.swing else {
                    continue;
                };
                if step.record.contact_state.is_none() || sw.t_brake.is_some() {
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
                    .map(|k| {
                        (
                            k.t() as f64,
                            bb_math::Vec3::new(
                                k.p().x() as f64,
                                k.p().y() as f64,
                                k.p().z() as f64,
                            ),
                        )
                    })
                    .collect();
                let spot = knots[0].1;
                let mut gone_most = 0.0f64;
                for s in timeline
                    .bat()
                    .unwrap()
                    .samples()
                    .unwrap()
                    .iter()
                    .filter(|s| s.t() as f64 > sw.t_c)
                {
                    let t = s.t() as f64;
                    let gone = at(&knots, t) - spot;
                    let knob = bb_math::Vec3::new(
                        s.knob().x() as f64,
                        s.knob().y() as f64,
                        s.knob().z() as f64,
                    );
                    let off = (knob - (sw.at(t).knob + gone)).norm();
                    assert!(
                        off < 2e-3,
                        "seed {seed} play {}: at {t:.3} s the bat is {off:.3} m from his hands",
                        step.play
                    );
                    gone_most = gone_most.max(gone.norm());
                }
                if gone_most > 0.05 {
                    carried += 1;
                }
                farthest = farthest.max(gone_most);
            }
        }
        assert!(
            carried > 20,
            "only {carried} hitters left the box with the bat still in hand"
        );
        assert!(
            farthest < 0.5,
            "the bat went {farthest:.2} m: he lets go when the swing ends"
        );
    }
}
