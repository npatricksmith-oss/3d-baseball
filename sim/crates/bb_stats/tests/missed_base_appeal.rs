//! OBR 9.06(d) hit-credit limits on missed-base appeals (`OutKind::Appeal`), plus
//! forced-runner missed-base appeals denying a hit (`rules-spec` §5.6, §10).
use bb_schema::ev::{self, EventBody};
use bb_stats::scorer::{Outcome, score_play};
use flatbuffers::{FlatBufferBuilder, UnionWIPOffset, WIPOffset};

const B: u16 = 10;
const R1: u16 = 11;
const R2: u16 = 12;

fn build_play(
    result: ev::PaResult,
    runners: &[(u16, u8)],
    has_first_touch: bool,
    touches: &[(u16, u8, f64)],
    outs: &[(u16, u8, ev::OutKind)],
    advances: &[(u16, u8, u8, ev::AdvanceCause)],
) -> Vec<u8> {
    let mut f = FlatBufferBuilder::new();
    let rs: Vec<_> = runners
        .iter()
        .map(|&(agent, base)| {
            ev::RunnerOnBase::create(&mut f, &ev::RunnerOnBaseArgs { agent, base })
        })
        .collect();
    let rs = f.create_vector(&rs);
    let ts: Vec<_> = touches
        .iter()
        .map(|&(runner, base, t)| {
            ev::ScorerTouch::create(&mut f, &ev::ScorerTouchArgs { runner, base, t })
        })
        .collect();
    let ts = f.create_vector(&ts);
    let empty_throws = f.create_vector::<WIPOffset<ev::ScorerThrow<'_>>>(&[]);
    let empty_carries = f.create_vector::<WIPOffset<ev::ScorerCarry<'_>>>(&[]);
    let first_touch_s = touches
        .iter()
        .find(|&&(r, b, _)| r == B && b == 1)
        .map(|&(_, _, t)| t)
        .unwrap_or_default();
    let at = bb_schema::vec3d([10.0, 80.0, 0.0]);
    let evidence = ev::ScorerEvidence::create(
        &mut f,
        &ev::ScorerEvidenceArgs {
            batter: B,
            runners: Some(rs),
            has_first_touch,
            first_touch_s,
            has_handling: true,
            first_handler: 0x108, // CF (outfield)
            has_secured: true,
            reference_fielder: 0x108,
            secured_at: Some(&at),
            throws: Some(empty_throws),
            carries: Some(empty_carries),
            touches: Some(ts),
            ..Default::default()
        },
    );
    let mut bodies: Vec<(EventBody, WIPOffset<UnionWIPOffset>)> =
        vec![(EventBody::ScorerEvidence, evidence.as_union_value())];
    for &(runner, from_base, to_base, cause) in advances {
        let a = ev::RunnerAdvanced::create(
            &mut f,
            &ev::RunnerAdvancedArgs {
                runner,
                from_base,
                to_base,
                cause,
                ..Default::default()
            },
        );
        bodies.push((EventBody::RunnerAdvanced, a.as_union_value()));
    }
    for &(runner, base, kind) in outs {
        let o = ev::RunnerOut::create(
            &mut f,
            &ev::RunnerOutArgs {
                runner,
                base,
                kind,
                ..Default::default()
            },
        );
        bodies.push((EventBody::RunnerOut, o.as_union_value()));
    }
    let pa = ev::PlateAppearanceEnded::create(
        &mut f,
        &ev::PlateAppearanceEndedArgs {
            batter: B,
            result,
            ..Default::default()
        },
    );
    bodies.push((EventBody::PlateAppearanceEnded, pa.as_union_value()));
    let evs: Vec<_> = bodies
        .into_iter()
        .map(|(body_type, body)| {
            ev::Event::create(
                &mut f,
                &ev::EventArgs {
                    body_type,
                    body: Some(body),
                    ..Default::default()
                },
            )
        })
        .collect();
    let evs = f.create_vector(&evs);
    let pr = ev::PlayRecord::create(
        &mut f,
        &ev::PlayRecordArgs {
            events: Some(evs),
            ..Default::default()
        },
    );
    f.finish(pr, None);
    f.finished_data().to_vec()
}

#[test]
fn batter_missing_first_is_an_out() {
    let bytes = build_play(
        ev::PaResult::Double,
        &[(B, 0)],
        false,
        &[(B, 2, 5.0)],
        &[(B, 1, ev::OutKind::Appeal)],
        &[],
    );
    let rec = flatbuffers::root::<ev::PlayRecord<'_>>(&bytes).unwrap();
    let ruling = score_play(rec, 0, 0.15).unwrap();
    assert_eq!(ruling.outcome, Outcome::Out);
}

#[test]
fn batter_missing_second_on_extra_base_hit_is_capped_at_single() {
    let bytes = build_play(
        ev::PaResult::Double,
        &[(B, 0)],
        true,
        &[(B, 1, 3.8), (B, 3, 7.0)],
        &[(B, 2, ev::OutKind::Appeal)],
        &[],
    );
    let rec = flatbuffers::root::<ev::PlayRecord<'_>>(&bytes).unwrap();
    let ruling = score_play(rec, 0, 0.15).unwrap();
    assert_eq!(ruling.outcome, Outcome::Hit(1));
}

#[test]
fn batter_missing_third_on_triple_is_capped_at_double() {
    let bytes = build_play(
        ev::PaResult::Triple,
        &[(B, 0)],
        true,
        &[(B, 1, 3.8), (B, 2, 7.0), (B, 4, 10.5)],
        &[(B, 3, ev::OutKind::Appeal)],
        &[],
    );
    let rec = flatbuffers::root::<ev::PlayRecord<'_>>(&bytes).unwrap();
    let ruling = score_play(rec, 0, 0.15).unwrap();
    assert_eq!(ruling.outcome, Outcome::Hit(2));
}

#[test]
fn batter_missing_second_on_triple_stops_at_last_consecutive_touch() {
    let bytes = build_play(
        ev::PaResult::Triple,
        &[(B, 0)],
        true,
        &[(B, 1, 3.8), (B, 3, 9.0)],
        &[(B, 2, ev::OutKind::Appeal)],
        &[],
    );
    let rec = flatbuffers::root::<ev::PlayRecord<'_>>(&bytes).unwrap();
    let ruling = score_play(rec, 0, 0.15).unwrap();
    assert_eq!(ruling.outcome, Outcome::Hit(1));
}

#[test]
fn forced_runner_missing_forced_base_denies_hit_as_fielders_choice() {
    let bytes = build_play(
        ev::PaResult::Unknown,
        &[(B, 0), (R1, 1)],
        true,
        &[(B, 1, 3.8), (R1, 3, 4.4)],
        &[(R1, 2, ev::OutKind::Appeal)],
        &[(B, 0, 1, ev::AdvanceCause::Unknown)],
    );
    let rec = flatbuffers::root::<ev::PlayRecord<'_>>(&bytes).unwrap();
    let ruling = score_play(rec, 0, 0.15).unwrap();
    assert_eq!(ruling.outcome, Outcome::FieldersChoice);
}

#[test]
fn unforced_runner_missing_third_keeps_batters_hit() {
    let bytes = build_play(
        ev::PaResult::Single,
        &[(B, 0), (R2, 2)],
        true,
        &[(B, 1, 3.8), (R2, 4, 4.6)],
        &[(R2, 3, ev::OutKind::Appeal)],
        &[(B, 0, 1, ev::AdvanceCause::Hit)],
    );
    let rec = flatbuffers::root::<ev::PlayRecord<'_>>(&bytes).unwrap();
    let ruling = score_play(rec, 0, 0.15).unwrap();
    assert_eq!(ruling.outcome, Outcome::Hit(1));
}
