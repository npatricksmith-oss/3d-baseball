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
        if c.t_tag.is_finite() {
            add(c.t_tag, MarkerKind::Tag, c.cover, c.base, bag);
        }
        if c.t_touch <= c.t_tag {
            add(c.t_touch, MarkerKind::BaseTouch, c.runner, c.base, bag);
        }
    }
}

/// BBTL without a pitch. Zero is the step toward the bag, not pitch release.
pub fn encode_pickoff(p: &Pickoff, st: &RulesState) -> Vec<u8> {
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
    let actors = actor_tracks(&mut fbb, &tracks);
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
    for d in &p.viz.runner_dives {
        marker(d.t_leave, MarkerKind::Dive, d.agent, d.hand_leave, 0.0);
        marker(d.t_up, MarkerKind::DiveUp, d.agent, d.hand_end, 0.0);
        end = end.max(d.t_up);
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
    let summary = Some(fbb.create_string(if p.out { "Picked off" } else { "Safe on throw over" }));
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
