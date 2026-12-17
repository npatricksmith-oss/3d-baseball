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

// The starter leaves a runner on. The first reliever gets that runner out
// and the batter reaches first. The batter scores off a second reliever.
fn check_run_charge(result: ev::PaResult, base: u8, kind: ev::OutKind, handler: Option<u16>, expected: [u32; 3]) {
    const PITCHER: u16 = 0x181;
    let fixture = &bb_game::game::Game::new(42, true).log_through(0);
    let header = log::frames(fixture).unwrap()[0];
    let roster = log::read(fixture).unwrap().header.config().unwrap().home().unwrap().roster().unwrap();
    let mut bullpen = roster.iter().filter(|p| p.position() == bb_schema::Position::P && p.agent_id() == 0 && p.field_agent_id() == 0);
    let (first_result, start_base) = if base == 4 { (ev::PaResult::Triple, 3) } else { (ev::PaResult::Walk, 1) };
    let mut w = LogWriter::new(header);
    for batter in 1..=3 {
        play(&mut w, batter - 1, |events, f| {
            let batter = batter as u16;
            if batter == 1 {
                let h = ev::HalfInningStarted::create(f, &ev::HalfInningStartedArgs { inning: 1, half: ev::HalfInning::Top });
                events.push((EventBody::HalfInningStarted, h.as_union_value()));
            } else {
                let sub = ev::Substitution::create(f, &ev::SubstitutionArgs {
                    in_agent: PITCHER, in_player: bullpen.next().unwrap().player_id(), position: bb_schema::Position::P, is_pitching_change: true, ..Default::default()
                });
                events.push((EventBody::Substitution, sub.as_union_value()));
            }
            let start = ev::PlateAppearanceStarted::create(f, &ev::PlateAppearanceStartedArgs { batter, ..Default::default() });
            events.push((EventBody::PlateAppearanceStarted, start.as_union_value()));
            let pitch = ev::PitchReleased::create(f, &ev::PitchReleasedArgs { pitcher: PITCHER, ..Default::default() });
            events.push((EventBody::PitchReleased, pitch.as_union_value()));
            if batter == 2 {
                if let Some(first_handler) = handler {
                    let runner = ev::RunnerOnBase::create(f, &ev::RunnerOnBaseArgs { agent: 1, base: start_base });
                    let hitter = ev::RunnerOnBase::create(f, &ev::RunnerOnBaseArgs { agent: batter, base: 0 });
                    let runners = f.create_vector(&[runner, hitter]);
                    let evidence = ev::ScorerEvidence::create(f, &ev::ScorerEvidenceArgs {
                        batter, runners: Some(runners), has_first_touch: true, first_touch_s: 4.0, has_handling: true, first_handler, ..Default::default()
                    });
                    events.push((EventBody::ScorerEvidence, evidence.as_union_value()));
                }
                let out = ev::RunnerOut::create(f, &ev::RunnerOutArgs { runner: 1, base, kind, ..Default::default() });
                events.push((EventBody::RunnerOut, out.as_union_value()));
            } else if batter == 3 {
                let run = ev::RunScored::create(f, &ev::RunScoredArgs { runner: 2, ..Default::default() });
                events.push((EventBody::RunScored, run.as_union_value()));
            }
            let (result, to_base) = match batter {
                1 => (first_result, start_base),
                2 => (result, 1),
                _ => (ev::PaResult::Double, 2),
            };
            let advance = ev::RunnerAdvanced::create(f, &ev::RunnerAdvancedArgs { runner: batter, to_base, ..Default::default() });
            events.push((EventBody::RunnerAdvanced, advance.as_union_value()));
            let end = ev::PlateAppearanceEnded::create(f, &ev::PlateAppearanceEndedArgs { batter, result, ..Default::default() });
            events.push((EventBody::PlateAppearanceEnded, end.as_union_value()));
        });
    }
    let log = w.finish(1, 0).0;
    let book = bb_stats::game::game_book(&log).unwrap();
    let score = box_score(&log).unwrap();
    if expected == [0, 1, 0] {
        assert_eq!(score.batting[0][1].singles, 1);
    } else {
        assert_eq!(book.sides[0].batters[1].lines[0].fc, 1);
    }
    assert_eq!(book.sides[1].pitchers.iter().map(|p| p.lines[0].r).collect::<Vec<_>>(), expected, "season book");
    assert_eq!(score.pitching[1].iter().map(|p| p.r).collect::<Vec<_>>(), expected, "box score");
}

#[test]
fn only_a_fielders_choice_transfers_the_inherited_run() {
    check_run_charge(ev::PaResult::Single, 3, ev::OutKind::Tag, None, [0, 1, 0]);
    check_run_charge(ev::PaResult::FieldersChoice, 2, ev::OutKind::Force, None, [1, 0, 0]);
}

#[test]
fn tag_at_home_uses_the_scorers_ruling() {
    // Same tag and same batter safe at first. The center fielder's throw
    // leaves a single, while the shortstop's play is a fielder's choice.
    check_run_charge(ev::PaResult::Unknown, 4, ev::OutKind::Tag, Some(0x188), [0, 1, 0]);
    check_run_charge(ev::PaResult::Unknown, 4, ev::OutKind::Tag, Some(0x186), [1, 0, 0]);
}
