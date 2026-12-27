use super::*;
use crate::{
    game::PlayViz,
    play::base_pos,
    running::{Contest, Pickoff},
};
use flatbuffers::{ForwardsUOffset, Vector, WIPOffset};
type Track = (u16, Vec<(f64, Vec3)>);

pub(super) fn actor_tracks<'a>(
    fbb: &mut FlatBufferBuilder<'a>,
    tracks: &[Track],
) -> Option<WIPOffset<Vector<'a, ForwardsUOffset<tl::ActorTrack<'a>>>>> {
    let mut actor_offs = Vec::new();
    for (id, s) in tracks {
        let knots: Vec<tl::RootKnot> = (0..s.len())
            .map(|i| {
                let (a, b) = (i.saturating_sub(1), (i + 1).min(s.len() - 1));
                // A knot that begins or ends a hold (the same spot as a neighbour) is at rest:
                // its velocity and facing must not look ahead to where he goes next (Codex
                // batter-presentation review #3).
                let holds = (a < i && s[a].1 == s[i].1) || (b > i && s[b].1 == s[i].1);
                let v = if b > a && !holds {
                    (s[b].1 - s[a].1) / (s[b].0 - s[a].0).max(1e-6)
                } else {
                    Vec3::ZERO
                };
                let yaw = if v.norm() > 0.5 { bb_math::m::atan2(v.x, v.y) } else { 0.0 };
                tl::RootKnot::new(s[i].0 as f32, &v3f(s[i].1), &v3f(v), yaw as f32)
            })
            .collect();
        let kv = fbb.create_vector(&knots);
        actor_offs.push(tl::ActorTrack::create(
            fbb,
            &tl::ActorTrackArgs {
                agent: *id,
                root: Some(kv),
                ..Default::default()
            },
        ));
    }
    let actors = if actor_offs.is_empty() {
        None
    } else {
        Some(fbb.create_vector(&actor_offs))
    };

    actors
}

pub(super) fn view_state<'a>(fbb: &mut FlatBufferBuilder<'a>, st: &RulesState) -> WIPOffset<ss::ViewState<'a>> {
    let runs = st.score();
    let away = ss::TeamView::create(
        fbb,
        &ss::TeamViewArgs {
            runs: runs[0].min(255) as u8,
            ..Default::default()
        },
    );
    let home = ss::TeamView::create(
        fbb,
        &ss::TeamViewArgs {
            runs: runs[1].min(255) as u8,
            ..Default::default()
        },
    );
    let base = |i: usize| st.bases[i].unwrap_or(0xFFFF);
    let view = ss::ViewState::create(
        fbb,
        &ss::ViewStateArgs {
            inning: st.inning,
            top: st.half == Half::Top,
            outs: st.outs,
            balls: st.balls,
            strikes: st.strikes,
            runner_1b: base(0),
            runner_2b: base(1),
            runner_3b: base(2),
            batter: st.batter,
            away: Some(away),
            home: Some(home),
            ..Default::default()
        },
    );
    view
}

/// The sampler holds its first knot. Hold the bag through the stop, take
/// the lead, then wait there for the read. Time zero is still release.
pub(super) fn setup(viz: &PlayViz, tracks: &mut [Track]) {
    let d = viz.delivery;
    let Some(set) = d.set else { return };
    for (id, v) in tracks {
        if let Some(i) = d.runners.iter().position(|x| *x == Some(*id)) {
            let bag = base_pos((i + 1) as u8);
            let lead = viz.standing.iter().find(|x| x.0 == *id).unwrap().1;
            let start = set + 0.12;
            let end = start + (lead - bag).norm() / crate::running::LEAD_PACE;
            v.splice(0..0, [(set, bag), (start, bag), (end, lead)]);
        } else if d.hold_first && *id & 0xff == 0x83 && d.commit < 0.0 {
            let hold = crate::running::hold_spot();
            v.splice(0..0, [(set, hold), (d.commit, hold)]);
        }
    }
}

type Marks<'a> = Vec<WIPOffset<tl::Marker<'a>>>;
pub(super) fn signals<'a>(fbb: &mut FlatBufferBuilder<'a>, marks: &mut Marks<'a>, viz: &PlayViz, contests: &[Contest]) {
    let Some(&(pitcher, mound)) = viz.standing.iter().find(|(id, _)| id & 0xff == 0x81) else {
        return;
    };
    let d = viz.delivery;
    let mut add = |t: f64, kind, agent, base, p| {
        marks.push(tl::Marker::create(
            fbb,
            &tl::MarkerArgs {
                t: t as f32,
                kind,
                agent,
                base,
                p: Some(&v3f(p)),
                margin_s: 0.0,
            },
        ));
    };
    add(d.set.unwrap_or(d.commit), MarkerKind::DeliveryStart, pitcher, 0, mound);
    if d.set.is_some() {
        let target = contests.iter().find(|c| c.pickoff).map_or(0, |c| c.base);
        add(d.commit, MarkerKind::FirstStep, pitcher, target, mound);
    }
    for c in contests {
        let bag = base_pos(c.base);
        if !c.pickoff {
            add(c.t_start, MarkerKind::FirstStep, c.runner, c.base, base_pos(c.base - 1));
            if c.t_touch - 0.45 < c.t_tag {
                add(c.t_touch - 0.45, MarkerKind::SlideStart, c.runner, c.base, bag);
            }
        }
        if c.tagged() {
            add(c.t_tag, MarkerKind::Tag, c.cover, c.base, bag);
        }
        if c.t_touch <= c.t_tag {
            add(c.t_touch, MarkerKind::BaseTouch, c.runner, c.base, bag);
        }
        for &(runner, base, t) in &c.onward {
            add(t, MarkerKind::BaseTouch, runner, base, base_pos(base));
        }
    }
}

/// How quickly a man gets up to a jog from standing, and slows to stop on his base, m/s² [E]:
/// an easy start, about a third of a sprinter's. Presentation only, like the jog itself.
pub(super) const JOG_ACCEL: f64 = 3.0;

/// How a man slows who has run on through a base, m/s² [E].
const COAST_MPS2: f64 = 4.0;

/// Slower than this as the ball goes dead, m/s [E], a man is taken as standing: he waits for
/// the call and starts from rest. Faster, he is running and goes on.
const RUNNING_MPS: f64 = 1.0;

/// Between two bases, m.
const BASE_L: f64 = 27.432;

/// The least distance ahead at which a running man joins the base path, m [E]: about two
/// running strides. Presentation only.
const JOIN_M: f64 = 4.0;

/// The cosine of the widest angle, 72 degrees, between the way a man runs and his way to the
/// next base for him to be going there [E]. A man who rounds a base crosses it at about 45
/// degrees, more on a tight turn; one who runs straight on through first is at 90 or more.
const SAME_WAY: f64 = 0.3;

/// How near a man on an awarded trot comes to the man ahead of him, along the base path, m
/// [E]. He may not pass him (OBR 5.09(b)(9), also on a home run). Presentation only.
const TROT_BEHIND_M: f64 = 3.0;

/// An awarded jog as the part of a track from knot `first` on, which ends on base `to`.
pub(super) struct Jog {
    pub first: usize,
    pub to: u8,
}

/// The way of a [`Jog`]: when he is how far along it, m, and where.
struct Way {
    knots: Vec<(f64, f64, Vec3)>,
    /// Where on the base path it ends, m from home plate.
    end_s: f64,
}

impl Way {
    fn new(track: &[(f64, Vec3)], jog: &Jog) -> Self {
        let part = &track[jog.first.min(track.len() - 1)..];
        let mut along = 0.0;
        let mut knots = vec![(part[0].0, 0.0, part[0].1)];
        for w in part.windows(2) {
            along += (w[1].1 - w[0].1).norm();
            knots.push((w[1].0, along, w[1].1));
        }
        Self {
            knots,
            end_s: jog.to as f64 * BASE_L,
        }
    }
    fn length(&self) -> f64 {
        self.knots.last().unwrap().1
    }
    /// How far along he is at time `t`.
    fn along(&self, t: f64) -> f64 {
        let i = self.knots.partition_point(|k| k.0 <= t);
        match (i.checked_sub(1).map(|j| self.knots[j]), self.knots.get(i)) {
            (Some(a), Some(b)) => a.1 + (b.1 - a.1) * (t - a.0) / (b.0 - a.0),
            (Some(a), None) => a.1,
            _ => 0.0,
        }
    }
    /// The same on the base path, m from home plate.
    fn s(&self, along: f64) -> f64 {
        self.end_s - self.length() + along
    }
    fn at(&self, along: f64) -> Vec3 {
        let i = self
            .knots
            .partition_point(|k| k.1 < along)
            .clamp(1, self.knots.len() - 1);
        let (a, b) = (self.knots[i - 1], self.knots[i]);
        if b.1 - a.1 < 1e-9 {
            return b.2;
        }
        a.2 + (b.2 - a.2) * ((along - a.1) / (b.1 - a.1)).clamp(0.0, 1.0)
    }
}

/// Slow a man's awarded jog down where he would come nearer than `TROT_BEHIND_M` to the man
/// `ahead` of him, or pass him: the hitter is at a run when his home run leaves, and a runner
/// who was tagging up starts from rest. His way stays the same.
pub(super) fn trot_behind(ahead: (&[(f64, Vec3)], &Jog), track: &mut Vec<(f64, Vec3)>, jog: &Jog) {
    const DT: f64 = 0.05;
    let own = Way::new(track, jog);
    let lead = Way::new(ahead.0, ahead.1);
    if own.knots.len() < 2 || lead.knots.len() < 2 {
        return;
    }
    // The man ahead is off the bases when he has come home.
    let lead_end = lead.knots.last().unwrap().0;
    let (start, end) = (own.knots[0].0, own.knots.last().unwrap().0);
    let steps = |to: f64| {
        (0..)
            .map(|k| start + DT * k as f64)
            .take_while(move |&t| t < to)
    };
    if steps(end.min(lead_end))
        .all(|t| lead.s(lead.along(t)) - own.s(own.along(t)) >= TROT_BEHIND_M)
    {
        return;
    }
    let pace = own
        .knots
        .windows(2)
        .map(|w| (w[1].1 - w[0].1) / (w[1].0 - w[0].0).max(1e-6))
        .fold(0.0, f64::max);
    let length = own.length();
    // The bases he passes: a knot on each, so that no straight line cuts a corner.
    let bases: Vec<f64> = (1..jog.to)
        .map(|b| b as f64 * BASE_L - own.s(0.0))
        .filter(|&d| d > 0.0 && d < length)
        .collect();
    let mut v = own.along(start + DT) / DT;
    let mut x = 0.0;
    let mut knots = vec![(start, own.at(0.0))];
    for k in 1..20 * crate::live::MAX_TRACK_SAMPLES {
        let t = start + DT * k as f64;
        let mut wanted = pace.min(bb_math::m::sqrt(2.0 * JOG_ACCEL * (length - x)));
        if t < lead_end {
            let gap = lead.s(lead.along(t)) - own.s(x);
            let pace_ahead = (lead.along(t) - lead.along(t - DT)) / DT;
            wanted = wanted.min((pace_ahead + gap - TROT_BEHIND_M).max(0.0));
        }
        v = wanted.clamp((v - COAST_MPS2 * DT).max(0.0), v + JOG_ACCEL * DT);
        // Never sooner than he would have gone with nobody there.
        let next = (x + v * DT).min(own.along(t)).max(x);
        for &base in bases.iter().filter(|&&b| x < b && b < next) {
            knots.push((t - DT * (next - base) / (next - x), own.at(base)));
        }
        x = next;
        if length - x < 0.02 {
            knots.push((t, own.at(length)));
            break;
        }
        if k % 2 == 0 {
            knots.push((t, own.at(x)));
        }
    }
    track.truncate(jog.first);
    track.extend(knots);
}

pub(super) fn award_jog(track: &mut Vec<(f64, Vec3)>, from: u8, to: u8, t_jog: f64, pace: f64) {
    // Never before his own take has stopped (his shuffle's braking can outlast the call).
    let t_jog = t_jog.max(track.last().unwrap().0);
    let (s_lo, s_hi) = (from as f64 * BASE_L, to as f64 * BASE_L);
    // A running man's live track can close with a knot a few hundredths of a second after
    // its last full step, on the same spot or only part of a step on. Going on from that
    // knot would show as a hitch in his stride, so he goes on from the full step before it.
    let n = track.len();
    if n > 2
        && track[n - 1].0 - track[n - 2].0 < 0.05
        && (track[n - 2].1 - track[n - 3].1).norm()
            > RUNNING_MPS * (track[n - 2].0 - track[n - 3].0)
    {
        track.pop();
    }
    // Where he already is on the base path (a batter may be past first when the ball
    // clears the fence, a runner on a walk is off the base with his lead): the nearest
    // point of his awarded stretch.
    let (t_last, here) = *track.last().unwrap();
    let mut s0 = s_lo;
    // (A runner who never moved is at his lead, not on the base: start from there too.)
    let mut best = f64::INFINITY;
    {
        let mut s = s_lo;
        for _ in 0..crate::live::MAX_TRACK_SAMPLES {
            if s > s_hi { break; }
            let d = (crate::live::path_pos(s) - here).norm();
            if d < best {
                (best, s0) = (d, s);
            }
            s += 0.25;
        }
    }
    // How he is moving as his track ends, over its last tenth of a second.
    let velocity = track
        .iter()
        .rev()
        .find(|k| k.0 <= t_last - 0.08)
        .map(|k| (here - k.1) / (t_last - k.0))
        .unwrap_or(Vec3::ZERO);
    // A man off the base path (a hitter in his box, a runner rounding a base) angles onto it
    // ahead of him, farther ahead if he is running, and no farther than the next base: he
    // has to touch it. He does not step sideways to the path's nearest point and turn there.
    let speed = velocity.norm();
    let mut next_base = ((s0 / BASE_L + 1e-9) as u8 + 1) as f64 * BASE_L;
    // The nearest point is found in steps of 0.25 m, so a man just past a base can come out
    // just short of it. Running away from it, he has touched it and is on his way to the next.
    if speed > RUNNING_MPS
        && next_base < s_hi
        && next_base - s0 < 0.25
        && (crate::live::path_pos(next_base) - here).dot(velocity) < 0.0
    {
        s0 = next_base;
        next_base += BASE_L;
    }
    // A running man joins the path at least `JOIN_M` ahead. Rounding a base he can be only
    // centimetres from the path, and a point that near lies off to his side: he would seem to
    // be running another way, and stop.
    let lead = if speed > RUNNING_MPS {
        (4.0 * best).max(JOIN_M)
    } else {
        2.0 * best
    };
    let s_on = (s0 + lead).min(next_base).min(s_hi);
    let on = crate::live::path_pos(s_on);
    let to_path = (on - here).norm();
    let length = to_path + (s_hi - s_on);
    if length <= 0.0 {
        return;
    }
    // A man the dead ball finds running that way, within `SAME_WAY` (the hitter and the
    // runners on a home run, anyone when a throw goes out of play), does not stop to start
    // again: he goes on from where his track ends, at the speed he has, and eases to the
    // jog's pace.
    let ahead = if to_path > 1e-6 {
        (on - here) / to_path
    } else {
        let step = (s_hi - s_on).min(0.25);
        (crate::live::path_pos(s_on + step) - on) / step
    };
    let (t_jog, v0) = if speed > RUNNING_MPS && velocity.dot(ahead) > SAME_WAY * speed {
        (t_last, speed)
    } else {
        (t_jog, 0.0)
    };
    // One who was running another way (on through first behind a runner who tags up) runs
    // that out before he goes back: nobody stops dead.
    if v0 == 0.0 && speed > RUNNING_MPS {
        let out = speed / COAST_MPS2;
        let stop = here + velocity * (0.5 * out);
        track.extend((1..=5).map(|k| {
            let left = 1.0 - 0.2 * k as f64;
            (
                t_last + (1.0 - left) * out,
                stop + (here - stop) * (left * left),
            )
        }));
        // He goes on from there.
        return award_jog(track, from, to, t_jog, pace);
    }
    // Anyone else stands where he is until he goes (root tracks interpolate linearly, so
    // without this knot he would drift toward the base path from the moment of release).
    // (When his take ends just as he goes, its last knot is already this one: two knots at
    // one time would break the sampler's strict order.)
    if t_jog > t_last {
        track.push((t_jog, here));
    }
    // He stops on his base. From standing his speed rises to the jog's pace at `JOG_ACCEL`,
    // holds, and falls at the same rate; on a short way he never reaches the pace. A man
    // already running comes to the pace from the speed he has, and one too close to his base
    // to stop at that rate brakes as hard as the distance asks.
    let stop_m = v0 * v0 / (2.0 * JOG_ACCEL);
    let (top, brake) = if length < stop_m {
        (v0, v0 * v0 / (2.0 * length))
    } else if v0 > pace {
        (pace, JOG_ACCEL)
    } else {
        (
            pace.min(bb_math::m::sqrt(JOG_ACCEL * length + 0.5 * v0 * v0)),
            JOG_ACCEL,
        )
    };
    let ease_s = (top - v0).abs() / JOG_ACCEL;
    let ease_m = 0.5 * (v0 + top) * ease_s;
    let (brake_s, brake_m) = (top / brake, top * top / (2.0 * brake));
    let hold_s = ((length - ease_m - brake_m) / top).max(0.0);
    let total_s = ease_s + hold_s + brake_s;
    let gone = |tau: f64| {
        if tau < ease_s {
            let rate = if top < v0 { -JOG_ACCEL } else { JOG_ACCEL };
            v0 * tau + 0.5 * rate * tau * tau
        } else if tau < ease_s + hold_s {
            ease_m + top * (tau - ease_s)
        } else {
            length - 0.5 * brake * (total_s - tau) * (total_s - tau)
        }
    };
    // A knot every 0.1 s, one where he comes onto the base path and one on each base he
    // passes: root tracks interpolate linearly, and a straight line between knots either
    // side of a corner would cut it.
    let mut times: Vec<f64> = (1..crate::live::MAX_TRACK_SAMPLES)
        .map(|k| 0.1 * k as f64)
        .take_while(|&tau| tau < total_s)
        .collect();
    let corners = core::iter::once(to_path)
        .chain(((from + 1)..to).map(|base| to_path + (base as f64 * BASE_L - s_on)));
    for d_corner in corners {
        if d_corner <= 1e-6 || d_corner >= length - 1e-6 {
            continue;
        }
        let (mut lo, mut hi) = (0.0, total_s);
        for _ in 0..60 {
            let mid = 0.5 * (lo + hi);
            if gone(mid) < d_corner {
                lo = mid
            } else {
                hi = mid
            }
        }
        times.retain(|&tau| (tau - hi).abs() > 0.03);
        times.push(hi);
    }
    times.sort_by(f64::total_cmp);
    for tau in times {
        let d = gone(tau);
        let at = if d < to_path {
            here + (on - here) * (d / to_path)
        } else {
            crate::live::path_pos(s_on + d - to_path)
        };
        track.push((t_jog + tau, at));
    }
    track.push((t_jog + total_s, crate::live::path_pos(s_hi)));
}

/// BBTL without a pitch. Zero is the step toward the bag, not pitch release.
pub fn encode_pickoff(p: &Pickoff, st: &RulesState, rosters: &crate::roster::Rosters) -> Vec<u8> {
    let mut fbb = FlatBufferBuilder::with_capacity(8192);
    let c = &p.contest;
    let mut tracks: Vec<Track> = p
        .viz
        .standing
        .iter()
        .map(|&(id, pos)| {
            (
                id,
                p.viz
                    .actors
                    .iter()
                    .find(|a| a.0 == id)
                    .map_or_else(|| vec![(0.0, pos)], |a| a.1.clone()),
            )
        })
        .collect();
    setup(&p.viz, &mut tracks);
    let mut marks = vec![];
    signals(&mut fbb, &mut marks, &p.viz, std::slice::from_ref(c));
    let mut end = c.t_touch.max(c.ball.last().unwrap().0) + 0.7;
    let mut marker = |t: f64, kind, agent, pos, margin: f64| {
        marks.push(tl::Marker::create(
            &mut fbb,
            &tl::MarkerArgs {
                t: t as f32,
                kind,
                agent,
                base: c.base,
                p: Some(&v3f(pos)),
                margin_s: margin as f32,
            },
        ))
    };
    marker(c.t_release, MarkerKind::ThrowRelease, c.thrower, c.ball[0].1, 0.0);
    if !c.wild {
        let &(t, at) = c.ball.last().unwrap();
        marker(t, MarkerKind::Catch, c.cover, at, 0.0);
        end = end.max(c.t_tag + 0.3);
    }
    if let Some((by, t)) = c.picked_up {
        marker(t, MarkerKind::Catch, by, c.ball.last().unwrap().1, 0.0);
    }
    for d in &p.viz.runner_dives {
        marker(d.t_leave, MarkerKind::Dive, d.agent, d.hand_leave, 0.0);
        marker(
            p.back_up_at(d),
            MarkerKind::DiveUp,
            d.agent,
            d.hand_end,
            0.0,
        );
        end = end.max(p.back_up_at(d));
    }
    if p.out {
        let margin = c.t_touch - c.t_tag;
        marker(
            c.t_tag + crate::umpire::call_delay(margin),
            MarkerKind::UmpireCall,
            c.runner,
            base_pos(c.base),
            margin,
        );
    }
    // On a ball still in play they have run already.
    end = c.onward.iter().fold(end, |end, o| end.max(o.2 + 0.6));
    let awards = if c.out_of_play { &p.awards[..] } else { &[] };
    // Let the diving runner get back on his feet before taking the award.
    let start = end;
    for &(runner, from, to) in awards {
        let Some((_, track)) = tracks.iter_mut().find(|a| a.0 == runner) else { continue };
        award_jog(track, from, to, start, 6.0);
        let (t, at) = *track.last().unwrap();
        end = end.max(t + 0.3);
        marks.push(tl::Marker::create(&mut fbb, &tl::MarkerArgs {
            t: t as f32, kind: MarkerKind::BaseTouch, agent: runner, base: to,
            p: Some(&v3f(at)), margin_s: 0.0,
        }));
    }
    let actors = actor_tracks(&mut fbb, &tracks);
    let markers = Some(fbb.create_vector(&marks));
    let knots: Vec<_> = c
        .ball
        .iter()
        .enumerate()
        .map(|(i, &(t, r))| {
            let (next, q) = c.ball[(i + 1).min(c.ball.len() - 1)];
            BallKnot::new(t as f32, &v3f(r), &v3f((q - r) * (1.0 / (next - t).max(1e-6))))
        })
        .collect();
    let kv = fbb.create_vector(&knots);
    let seg = tl::BallSegment::create(
        &mut fbb,
        &tl::BallSegmentArgs {
            mode: BallMode::Flight,
            knots: Some(kv),
            ..Default::default()
        },
    );
    let segments = Some(fbb.create_vector(&[seg]));
    let ball = Some(tl::BallTrack::create(&mut fbb, &tl::BallTrackArgs { segments }));
    let view_after = Some(view_state(&mut fbb, st));
    let by = crate::credits::by(c.thrower, rosters);
    let summary = Some(fbb.create_string(&if p.out {
        "Picked off".to_string()
    } else if p.awards.iter().any(|a| a.2 == 4) {
        format!("Throwing error{by} on pickoff — run scores")
    } else if let Some(&(_, base, _)) = c.onward.first() {
        let base = if base == 2 { "second" } else { "third" };
        format!("Throwing error{by} on pickoff — runner goes to {base}")
    } else if !p.awards.is_empty() {
        format!("Throwing error{by} on pickoff — one base awarded")
    } else if c.throwing_error() {
        format!("Safe on pickoff — throwing error{by}")
    } else {
        "Safe on throw over".to_string()
    }));
    let root = tl::PlayTimeline::create(
        &mut fbb,
        &tl::PlayTimelineArgs {
            play_index: p.before_pitch,
            actors,
            markers,
            ball,
            summary,
            batter: p.batter,
            duration_s: end as f32,
            view_after,
            ..Default::default()
        },
    );
    fbb.finish(root, Some("BBTL"));
    fbb.finished_data().to_vec()
}
