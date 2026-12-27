//! Sacrifice bunts, OBR 9.08(a)-(c): who gave himself up, and who is charged with a time at bat.
use bb_schema::ev::{self, EventBody};
use bb_stats::scorer::{Outcome, PlayRuling, score_play};
use flatbuffers::{FlatBufferBuilder, UnionWIPOffset, WIPOffset};

const BATTER: u16 = 7;
const RUNNER: u16 = 4;

/// A bunt with a runner on first: what became of him and of the batter (`None`: he is safe).
struct Bunt {
    kind: ev::Bunt,
    runner_out: Option<ev::OutKind>,
    batter_out: Option<ev::OutKind>,
    /// They tried for the runner, and by this much a clean play had him, s.
    tried: Option<f64>,
    outs: u32,
}
const GOOD: Bunt = Bunt {
    kind: ev::Bunt::Sacrifice,
    runner_out: None,
    batter_out: Some(ev::OutKind::Force),
    tried: None,
    outs: 0,
};

fn judge(b: &Bunt) -> PlayRuling {
    let mut f = FlatBufferBuilder::new();
    let runners = [(BATTER, 0), (RUNNER, 1)].map(|(agent, base)| {
        ev::RunnerOnBase::create(&mut f, &ev::RunnerOnBaseArgs { agent, base })
    });
    let runners = f.create_vector(&runners);
    let throw = ev::ScorerThrow::create(
        &mut f,
        &ev::ScorerThrowArgs {
            base: 2,
            runner: RUNNER,
            attempted_out: b.tried.is_some(),
            batter_goal: 1,
            ..Default::default()
        },
    );
    let throws = f.create_vector(&[throw]);
    let at = bb_schema::vec3d([3.0, 9.0, 0.0]);
    let evidence = ev::ScorerEvidence::create(
        &mut f,
        &ev::ScorerEvidenceArgs {
            bunt: b.kind,
            has_secured: true,
            reference_fielder: 3,
            secured_at: Some(&at),
            batter: BATTER,
            runners: Some(runners),
            has_first_touch: b.batter_out.is_none(),
            first_touch_s: 4.5,
            has_handling: true,
            first_handler: 3,
            has_margin: b.tried.is_some(),
            clean_play_margin_s: b.tried.unwrap_or_default(),
            throws: Some(throws),
            ..Default::default()
        },
    );
    let mut bodies: Vec<(EventBody, WIPOffset<UnionWIPOffset>)> =
        vec![(EventBody::ScorerEvidence, evidence.as_union_value())];
    for (runner, base, out) in [(RUNNER, 2, b.runner_out), (BATTER, 1, b.batter_out)] {
        bodies.push(match out {
            Some(kind) => {
                let base = if kind == ev::OutKind::FlyOut { 0 } else { base };
                let o = ev::RunnerOut::create(
                    &mut f,
                    &ev::RunnerOutArgs {
                        runner,
                        base,
                        kind,
                        ..Default::default()
                    },
                );
                (EventBody::RunnerOut, o.as_union_value())
            }
            None if runner == RUNNER && b.batter_out == Some(ev::OutKind::FlyOut) => continue,
            None => {
                let a = ev::RunnerAdvanced::create(
                    &mut f,
                    &ev::RunnerAdvancedArgs {
                        runner,
                        to_base: base,
                        ..Default::default()
                    },
                );
                (EventBody::RunnerAdvanced, a.as_union_value())
            }
        });
    }
    let end = ev::PlateAppearanceEnded::create(
        &mut f,
        &ev::PlateAppearanceEndedArgs {
            batter: BATTER,
            result: ev::PaResult::Unknown,
            ..Default::default()
        },
    );
    bodies.push((EventBody::PlateAppearanceEnded, end.as_union_value()));
    let events: Vec<_> = bodies
        .into_iter()
        .enumerate()
        .map(|(seq, (body_type, body))| {
            ev::Event::create(
                &mut f,
                &ev::EventArgs {
                    seq: seq as u32,
                    body_type,
                    body: Some(body),
                    ..Default::default()
                },
            )
        })
        .collect();
    let events = f.create_vector(&events);
    let play = ev::PlayRecord::create(
        &mut f,
        &ev::PlayRecordArgs {
            play_index: 1,
            events: Some(events),
        },
    );
    f.finish(play, None);
    score_play(
        flatbuffers::root::<ev::PlayRecord>(f.finished_data()).unwrap(),
        b.outs,
        0.15,
    )
    .unwrap()
}

#[test]
fn a_batter_out_at_first_who_moves_the_runner_up_has_a_sacrifice() {
    let r = judge(&GOOD);
    assert_eq!((r.outcome, r.sacrifice_bunt), (Outcome::Out, true));
    assert!(!r.sacrifice_fly);
}

#[test]
fn it_is_no_sacrifice_when_a_runner_is_put_out() {
    let forced = Bunt {
        runner_out: Some(ev::OutKind::Force),
        batter_out: None,
        tried: Some(0.4),
        ..GOOD
    };
    let r = judge(&forced);
    assert_eq!(
        (r.outcome, r.sacrifice_bunt),
        (Outcome::FieldersChoice, false)
    );
}

#[test]
fn he_keeps_the_sacrifice_when_they_try_for_the_runner_and_miss() {
    let r = judge(&Bunt {
        batter_out: None,
        tried: Some(0.4),
        ..GOOD
    });
    assert_eq!(
        (r.outcome, r.sacrifice_bunt),
        (Outcome::FieldersChoice, true)
    );
}

#[test]
fn a_bunt_for_a_hit_a_caught_bunt_and_one_with_two_outs_are_times_at_bat() {
    for b in [
        Bunt {
            kind: ev::Bunt::ForHit,
            ..GOOD
        },
        Bunt {
            kind: ev::Bunt::None,
            ..GOOD
        },
        Bunt {
            batter_out: Some(ev::OutKind::FlyOut),
            ..GOOD
        },
        Bunt { outs: 2, ..GOOD },
    ] {
        assert!(!judge(&b).sacrifice_bunt);
    }
}

#[test]
fn a_clean_hit_on_a_sacrifice_is_a_hit() {
    let r = judge(&Bunt {
        batter_out: None,
        ..GOOD
    });
    assert_eq!((r.outcome, r.sacrifice_bunt), (Outcome::Hit(1), false));
}
