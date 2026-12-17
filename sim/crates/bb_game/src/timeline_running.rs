//! Timeline pieces shared by pitches and throws over.
use super::*;

pub(super) fn actor_tracks<'a>(
    fbb: &mut FlatBufferBuilder<'a>,
    tracks: &[(u16, Vec<(f64, Vec3)>)],
) -> Option<
    flatbuffers::WIPOffset<
        flatbuffers::Vector<'a, flatbuffers::ForwardsUOffset<tl::ActorTrack<'a>>>,
    >,
> {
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
                let yaw = if v.norm() > 0.5 {
                    bb_math::m::atan2(v.x, v.y)
                } else {
                    0.0
                };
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
pub(super) fn view_after<'a>(
    fbb: &mut FlatBufferBuilder<'a>,
    st: &RulesState,
) -> flatbuffers::WIPOffset<ss::ViewState<'a>> {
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

pub fn encode_pickoff(p: &crate::running_game::Pickoff, st: &RulesState) -> Vec<u8> {
    let mut fbb = FlatBufferBuilder::new();
    let race = &p.race;
    let mut tracks = Vec::new();
    for &(id, spot) in &p.standing {
        let track = if id == p.runner {
            p.track.clone()
        } else if id == p.cover && race.t_cover_bag > race.cover_track[0].0 {
            race.cover_track.clone()
        } else {
            vec![(p.set, spot)]
        };
        tracks.push((id, track));
    }
    let actors = actor_tracks(&mut fbb, &tracks);
    let knots: Vec<_> = race
        .ball
        .iter()
        .enumerate()
        .map(|(i, &(t, r))| {
            let a = race.ball[i.saturating_sub(1)];
            let b = race.ball[(i + 1).min(race.ball.len() - 1)];
            BallKnot::new(t as f32, &v3f(r), &v3f((b.1 - a.1) / (b.0 - a.0)))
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
    let segments = fbb.create_vector(&[seg]);
    let ball = tl::BallTrack::create(
        &mut fbb,
        &tl::BallTrackArgs {
            segments: Some(segments),
        },
    );
    let mut marks = Vec::new();
    let bag = crate::play::base_pos(p.base);
    let d = p.dive;
    let mut mark = |t: f64, kind, agent, at, margin: f64| {
        marks.push(tl::Marker::create(
            &mut fbb,
            &tl::MarkerArgs {
                t: t as f32,
                kind,
                agent,
                base: p.base,
                p: Some(&v3f(at)),
                margin_s: margin as f32,
            },
        ));
    };
    mark(
        p.set,
        MarkerKind::DeliveryStart,
        p.pitcher,
        p.standing[0].1,
        0.0,
    );
    mark(0.0, MarkerKind::FirstStep, p.pitcher, p.standing[0].1, 0.0);
    mark(
        race.t_release,
        MarkerKind::ThrowRelease,
        p.pitcher,
        race.ball[0].1,
        0.0,
    );
    if race.t_tag.is_finite() {
        mark(
            race.t_receive,
            MarkerKind::Catch,
            p.cover,
            race.receive_at,
            0.0,
        );
        mark(race.t_tag, MarkerKind::Tag, p.cover, bag, 0.0);
    }
    if d.t_leave < d.t_end {
        mark(d.t_leave, MarkerKind::Dive, p.runner, d.hand_leave, 0.0);
        mark(d.t_up, MarkerKind::DiveUp, p.runner, d.hand_end, 0.0);
    }
    if p.safe {
        mark(d.t_end, MarkerKind::BaseTouch, p.runner, bag, 0.0);
    } else {
        let gap = race.t_touch - race.t_tag;
        mark(
            race.t_tag + crate::umpire::call_delay(gap),
            MarkerKind::UmpireCall,
            p.runner,
            bag,
            gap,
        );
    }
    let markers = fbb.create_vector(&marks);
    let view = view_after(&mut fbb, st);
    let text = format!(
        "Throw to {}, {}",
        ["", "first", "second", "third"][p.base as usize],
        if p.safe { "back safe" } else { "picked off" }
    );
    let summary = fbb.create_string(&text);
    let root = tl::PlayTimeline::create(
        &mut fbb,
        &tl::PlayTimelineArgs {
            play_index: p.play,
            batter: p.batter,
            duration_s: d.t_up.max(race.t_receive + 0.7) as f32,
            actors,
            ball: Some(ball),
            markers: Some(markers),
            summary: Some(summary),
            view_after: Some(view),
            ..Default::default()
        },
    );
    fbb.finish(root, Some("BBTL"));
    fbb.finished_data().to_vec()
}
