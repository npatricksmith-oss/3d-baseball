use bb_schema::ev::{self, Event, EventArgs, EventBody};
use bb_schema::log::{self, LogWriter};
use bb_stats::box_score;
use flatbuffers::FlatBufferBuilder;

fn play(w: &mut LogWriter, index: u32, build: impl FnOnce(&mut Vec<(EventBody, flatbuffers::WIPOffset<flatbuffers::UnionWIPOffset>)>, &mut FlatBufferBuilder<'_>)) {
    w.write_play(index, |fbb| {
        let mut bodies = Vec::new();
        build(&mut bodies, fbb);
        let evs: Vec<_> = bodies
            .into_iter()
            .enumerate()
            .map(|(i, (body_type, body))| Event::create(fbb, &EventArgs { seq: i as u32, t: i as f64, body_type, body: Some(body) }))
            .collect();
        fbb.create_vector(&evs)
    });
}

#[test]
fn only_a_fielders_choice_transfers_the_inherited_run() {
    const PITCHER: u16 = 0x181;
    let fixture = &bb_game::game::Game::new(42, true).log_through(0);
    let header = log::frames(fixture).unwrap()[0];
    let roster = log::read(fixture).unwrap().header.config().unwrap().home().unwrap().roster().unwrap();
    let reliever = roster.iter().find(|p| p.position() == bb_schema::Position::P && p.agent_id() == 0 && p.field_agent_id() == 0).unwrap();
    for (result, base, kind, expected) in [
        (ev::PaResult::Single, 3, ev::OutKind::Tag, [0, 1]),
        (ev::PaResult::FieldersChoice, 2, ev::OutKind::Force, [1, 0]),
    ] {
        let mut w = LogWriter::new(header);
        for batter in 1..=2 {
            play(&mut w, batter - 1, |events, f| {
                let batter = batter as u16;
                if batter == 1 {
                    let h = ev::HalfInningStarted::create(f, &ev::HalfInningStartedArgs { inning: 1, half: ev::HalfInning::Top });
                    events.push((EventBody::HalfInningStarted, h.as_union_value()));
                } else {
                    let sub = ev::Substitution::create(f, &ev::SubstitutionArgs {
                        in_agent: PITCHER, in_player: reliever.player_id(), position: bb_schema::Position::P, is_pitching_change: true, ..Default::default()
                    });
                    events.push((EventBody::Substitution, sub.as_union_value()));
                }
                let start = ev::PlateAppearanceStarted::create(f, &ev::PlateAppearanceStartedArgs { batter, ..Default::default() });
                events.push((EventBody::PlateAppearanceStarted, start.as_union_value()));
                let pitch = ev::PitchReleased::create(f, &ev::PitchReleasedArgs { pitcher: PITCHER, ..Default::default() });
                events.push((EventBody::PitchReleased, pitch.as_union_value()));
                if batter == 2 {
                    let out = ev::RunnerOut::create(f, &ev::RunnerOutArgs { runner: 1, base, kind, ..Default::default() });
                    events.push((EventBody::RunnerOut, out.as_union_value()));
                }
                let advance = ev::RunnerAdvanced::create(f, &ev::RunnerAdvancedArgs { runner: batter, to_base: 1, ..Default::default() });
                events.push((EventBody::RunnerAdvanced, advance.as_union_value()));
                let end = ev::PlateAppearanceEnded::create(f, &ev::PlateAppearanceEndedArgs {
                    batter, result: if batter == 1 { ev::PaResult::Walk } else { result }, ..Default::default()
                });
                events.push((EventBody::PlateAppearanceEnded, end.as_union_value()));
            });
        }
        play(&mut w, 2, |events, f| {
            let run = ev::RunScored::create(f, &ev::RunScoredArgs { runner: 2, ..Default::default() });
            events.push((EventBody::RunScored, run.as_union_value()));
        });
        let log = w.finish(1, 0).0;
        let book = bb_stats::game::game_book(&log).unwrap();
        let score = box_score(&log).unwrap();
        let season = book.sides[1].pitchers.iter().map(|p| p.lines[0].r).collect::<Vec<_>>();
        let game = score.pitching[1].iter().map(|p| p.r).collect::<Vec<_>>();
        assert_eq!((season, game), (expected.to_vec(), expected.to_vec()), "{result:?}");
    }
}
