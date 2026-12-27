//! OBR 9.12 on hand-made misplay rows: which misplay is an error, and what it cost.
use bb_schema::ev::{self, ErrorKind, EventBody, ScorerMisplayArgs};
use bb_stats::errors::{FieldingError, fielding_errors};
use bb_stats::scorer::{Outcome, score_play};
use flatbuffers::FlatBufferBuilder;

const BATTER: u16 = 7;
const RUNNER: u16 = 4;
const SHORTSTOP: u16 = 134;
const FIRST_BASEMAN: u16 = 131;

/// A play in which the batter reached `base` on a ball to short, with these misplays.
fn play(base: u8, misplays: &[ScorerMisplayArgs]) -> Vec<u8> {
    let mut f = FlatBufferBuilder::new();
    let at_start = |agent, base| ev::RunnerOnBaseArgs { agent, base };
    let runners = [(BATTER, 0), (RUNNER, 1)]
        .map(|(agent, base)| ev::RunnerOnBase::create(&mut f, &at_start(agent, base)));
    let runners = f.create_vector(&runners);
    let rows: Vec<_> = misplays
        .iter()
        .map(|m| ev::ScorerMisplay::create(&mut f, m))
        .collect();
    let rows = f.create_vector(&rows);
    let evidence = ev::ScorerEvidenceArgs {
        batter: BATTER,
        runners: Some(runners),
        has_first_touch: true,
        first_touch_s: 4.5,
        has_secured: true,
        reference_fielder: SHORTSTOP,
        has_handling: true,
        first_handler: SHORTSTOP,
        // Past the misplay the batter was safe by a step.
        has_margin: true,
        clean_play_margin_s: -0.1,
        misplays: Some(rows),
        ..Default::default()
    };
    let evidence = ev::ScorerEvidence::create(&mut f, &evidence).as_union_value();
    let advanced = ev::RunnerAdvancedArgs {
        runner: BATTER,
        to_base: base,
        ..Default::default()
    };
    let advanced = ev::RunnerAdvanced::create(&mut f, &advanced).as_union_value();
    let ended = ev::PlateAppearanceEndedArgs {
        batter: BATTER,
        result: ev::PaResult::Unknown,
        ..Default::default()
    };
    let ended = ev::PlateAppearanceEnded::create(&mut f, &ended).as_union_value();
    let events: Vec<_> = [
        (EventBody::ScorerEvidence, evidence),
        (EventBody::RunnerAdvanced, advanced),
        (EventBody::PlateAppearanceEnded, ended),
    ]
    .into_iter()
    .enumerate()
    .map(|(seq, (body_type, body))| {
        let event = ev::EventArgs {
            seq: seq as u32,
            body_type,
            body: Some(body),
            ..Default::default()
        };
        ev::Event::create(&mut f, &event)
    })
    .collect();
    let events = f.create_vector(&events);
    let record = ev::PlayRecordArgs {
        play_index: 1,
        events: Some(events),
    };
    let record = ev::PlayRecord::create(&mut f, &record);
    f.finish(record, None);
    f.finished_data().to_vec()
}

fn read(bytes: &[u8]) -> (Vec<FieldingError>, Outcome) {
    let play = flatbuffers::root::<ev::PlayRecord>(bytes).unwrap();
    (
        fielding_errors(play),
        score_play(play, 0, 0.15).unwrap().outcome,
    )
}

/// The shortstop fumbles an easy ground ball, and the batter would have been out by a step.
fn fumble() -> ScorerMisplayArgs {
    ScorerMisplayArgs {
        fielder: SHORTSTOP,
        kind: ErrorKind::Fielding,
        t: 1.5,
        runner: BATTER,
        base: 1,
        lost_out: true,
        clean_margin_s: 0.5,
        reach_frac: 0.4,
        ball_speed_mps: 25.0,
        in_place: true,
        ..Default::default()
    }
}

fn wild_throw() -> ScorerMisplayArgs {
    ScorerMisplayArgs {
        kind: ErrorKind::Throwing,
        t: 2.5,
        ..fumble()
    }
}

#[test]
fn an_easy_ball_fumbled_is_an_error_and_not_a_hit() {
    let (errors, outcome) = read(&play(1, &[fumble()]));
    assert_eq!(errors.len(), 1);
    assert_eq!(
        (errors[0].fielder, errors[0].lost_out),
        (SHORTSTOP, Some((BATTER, 1)))
    );
    assert_eq!(outcome, Outcome::ReachedOnError);
}

/// MLB's scorers give the batter a hit when even a good throw would have made it close
/// (docs/calibration/2026-12-26-who-makes-the-errors.md).
#[test]
fn a_wild_throw_on_a_close_play_is_a_hit() {
    let mut close = wild_throw();
    close.clean_margin_s = 0.2;
    assert_eq!(read(&play(1, &[close])), (vec![], Outcome::Hit(1)));
    let mut easy = wild_throw();
    easy.clean_margin_s = 0.4;
    assert_eq!(read(&play(1, &[easy])).1, Outcome::ReachedOnError);
    // A base it gave away needs no more than the usual step.
    let mut base = wild_throw();
    base.clean_margin_s = 0.2;
    (base.lost_out, base.from_base, base.base) = (false, 1, 2);
    assert_eq!(read(&play(2, &[base])).0.len(), 1);
}

/// OBR Definitions, ordinary effort; 9.05(a)(1) and (3).
#[test]
fn a_hard_chance_missed_is_a_hit() {
    let mut late = fumble();
    late.clean_margin_s = 0.05;
    let mut diving = fumble();
    diving.off_feet = true;
    let mut smashed = fumble();
    smashed.ball_speed_mps = 45.0;
    for chance in [late, diving, smashed] {
        assert_eq!(read(&play(1, &[chance])), (vec![], Outcome::Hit(1)));
    }
}

#[test]
fn a_wild_throw_is_the_throwers_and_a_dropped_one_the_receivers() {
    let mut dropped = fumble();
    (dropped.kind, dropped.fielder) = (ErrorKind::Catching, FIRST_BASEMAN);
    for (row, by) in [(wild_throw(), SHORTSTOP), (dropped, FIRST_BASEMAN)] {
        let (errors, outcome) = read(&play(1, &[row]));
        assert_eq!(errors[0].fielder, by);
        assert_eq!(outcome, Outcome::ReachedOnError);
    }
}

/// OBR 9.12(d)(3): a wild throw for the second out of a double play is an error only for the
/// bases it gives away; a good throw dropped is an error (Comment).
#[test]
fn a_double_play_is_never_assumed_on_a_wild_throw() {
    assert_eq!(read(&play(1, &[wild_relay()])).0, vec![]);
    let mut extra = wild_throw();
    (extra.after_out, extra.lost_out, extra.from_base, extra.base) = (true, false, 1, 2);
    let (errors, _) = read(&play(2, &[wild_relay(), extra]));
    assert_eq!(
        (errors.len(), errors[0].lost_out, &errors[0].advanced),
        (1, None, &vec![(BATTER, 1, 2)])
    );
    let mut dropped = wild_relay();
    (dropped.kind, dropped.fielder) = (ErrorKind::Catching, FIRST_BASEMAN);
    assert_eq!(read(&play(1, &[dropped])).0.len(), 1);
}

fn wild_relay() -> ScorerMisplayArgs {
    let mut relay = wild_throw();
    relay.after_out = true;
    relay
}

/// OBR 9.06(e): a base taken on an error is no part of the hit.
#[test]
fn a_single_and_an_error_is_not_a_double() {
    let mut extra = wild_throw();
    (extra.lost_out, extra.from_base, extra.base) = (false, 1, 2);
    let (errors, outcome) = read(&play(2, &[extra]));
    assert_eq!(errors.len(), 1);
    assert_eq!(outcome, Outcome::Hit(1));
}

/// He had his single; the wild throw only saved him from the out at second.
#[test]
fn an_error_that_saves_him_at_second_leaves_his_single() {
    let mut saved = wild_throw();
    saved.base = 2;
    let (errors, outcome) = read(&play(2, &[saved]));
    assert_eq!(errors[0].lost_out, Some((BATTER, 2)));
    assert_eq!(outcome, Outcome::Hit(1));
}

/// OBR 9.06(b) Comment: the runner from first is saved at third by an error, so the batter who
/// took second on the throw has a single.
#[test]
fn a_runner_saved_at_third_limits_the_hit_as_an_out_does() {
    let mut saved = wild_throw();
    (saved.runner, saved.base) = (RUNNER, 3);
    assert_eq!(read(&play(2, &[saved])).1, Outcome::Hit(1));
}

/// A fumble with time left to throw him out cost nothing; the wild throw after it did.
#[test]
fn one_lost_out_is_one_error() {
    let (errors, _) = read(&play(1, &[fumble(), wild_throw()]));
    assert_eq!(errors.len(), 1);
    assert_eq!(errors[0].kind, ErrorKind::Throwing);
}
