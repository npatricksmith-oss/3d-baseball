//! Extra bases taken and outs on the bases (stats-engine-spec §2.1), one play at a time.

use bb_schema::ev::{self, Event, EventArgs, EventBody, GameEndReason, OutKind};
use bb_schema::log::{self, LogWriter};
use bb_stats::rates::{EV_OOB, EV_XB, state};
use bb_stats::running::{Ran, read};
use bb_stats::scorer::{Outcome, PlayRuling};

const BATTER: u16 = 9;

/// What the runners did on one ball in play. `on`: runners and their bases. `ends`: who moved to
/// which base (4: scored). `outs`: who was put out, how and where.
fn ran(
    outcome: Outcome,
    before: u32,
    on: &[(u16, u8)],
    ends: &[(u16, u8)],
    outs: &[(u16, OutKind, u8)],
    walk_off: bool,
) -> Vec<Ran> {
    let fixture = &bb_game::game::Game::new(42, true).log_through(0);
    let mut w = LogWriter::new(log::frames(fixture).unwrap()[0]);
    w.write_play(0, |f| {
        let mut bodies = Vec::new();
        for &(runner, to_base) in ends {
            bodies.push(if to_base == 4 {
                let run = ev::RunScoredArgs {
                    runner,
                    ..Default::default()
                };
                (
                    EventBody::RunScored,
                    ev::RunScored::create(f, &run).as_union_value(),
                )
            } else {
                let step = ev::RunnerAdvancedArgs {
                    runner,
                    to_base,
                    ..Default::default()
                };
                (
                    EventBody::RunnerAdvanced,
                    ev::RunnerAdvanced::create(f, &step).as_union_value(),
                )
            });
        }
        for &(runner, kind, base) in outs {
            let out = ev::RunnerOutArgs {
                runner,
                kind,
                base,
                ..Default::default()
            };
            bodies.push((
                EventBody::RunnerOut,
                ev::RunnerOut::create(f, &out).as_union_value(),
            ));
        }
        if walk_off {
            let end = ev::GameEndedArgs {
                reason: GameEndReason::WalkOff,
                ..Default::default()
            };
            bodies.push((
                EventBody::GameEnded,
                ev::GameEnded::create(f, &end).as_union_value(),
            ));
        }
        let events: Vec<_> = bodies
            .into_iter()
            .enumerate()
            .map(|(i, (body_type, body))| {
                let args = EventArgs {
                    seq: i as u32,
                    t: i as f64,
                    body_type,
                    body: Some(body),
                };
                Event::create(f, &args)
            })
            .collect();
        f.create_vector(&events)
    });
    let bytes = w.finish(0, 0).0;
    let ruling = PlayRuling {
        batter: BATTER,
        outcome,
        choice_base: None,
        sacrifice_fly: false,
        sacrifice_bunt: false,
        rbi: 0,
        ground_double_play: outcome == Outcome::Out
            && outs.len() == 2
            && outs[0].1 == OutKind::Force,
    };
    read(
        log::read(&bytes).unwrap().plays[0],
        &ruling,
        &on.iter().copied().collect(),
        before,
    )
}

/// (runner, a chance, taken, out).
fn counts(ran: &[Ran]) -> Vec<(u16, bool, bool, bool)> {
    ran.iter()
        .map(|r| (r.runner, r.chance, r.taken, r.out))
        .collect()
}

#[test]
fn an_extra_base_is_one_more_than_the_hit_carries_him() {
    let single =
        |on: &[(u16, u8)], ends: &[(u16, u8)]| ran(Outcome::Hit(1), 1, on, ends, &[], false);
    // First to third on a single, against stopping at second.
    let third = single(&[(1, 1)], &[(1, 3), (BATTER, 1)]);
    assert_eq!(counts(&third), [(1, true, true, false)]);
    assert_eq!(
        third[0].step,
        Some((EV_XB, state(1, 0b011), Some(state(1, 0b101)), 0))
    );
    assert_eq!(
        counts(&single(&[(1, 1)], &[(1, 2), (BATTER, 1)])),
        [(1, true, false, false)]
    );
    // Second to home on a single, against stopping at third.
    let home = single(&[(2, 2)], &[(2, 4), (BATTER, 1)]);
    assert_eq!(counts(&home), [(2, true, true, false)]);
    assert_eq!(
        home[0].step,
        Some((EV_XB, state(1, 0b101), Some(state(1, 0b001)), 1))
    );
    // First to home on a double. A man on third has no choice to make.
    let double = ran(
        Outcome::Hit(2),
        0,
        &[(1, 1), (3, 3)],
        &[(1, 4), (3, 4), (BATTER, 2)],
        &[],
        false,
    );
    assert_eq!(counts(&double), [(1, true, true, false)]);
    // He could not have stopped at second behind a man who stayed there: no run value.
    let blocked = single(&[(1, 1), (2, 2)], &[(1, 2), (2, 3), (BATTER, 1)]);
    assert_eq!(
        counts(&blocked),
        [(1, true, false, false), (2, true, false, false)]
    );
    assert!(blocked.iter().all(|r| r.step.is_none()));
    // No runner has a choice on a triple, a home run or a walk.
    for (outcome, ends) in [
        (Outcome::Hit(3), [(1, 4), (BATTER, 3)]),
        (Outcome::Hit(4), [(1, 4), (BATTER, 4)]),
        (Outcome::Walk, [(1, 2), (BATTER, 1)]),
    ] {
        assert!(ran(outcome, 0, &[(1, 1)], &ends, &[], false).is_empty());
    }
}

#[test]
fn the_winning_run_ends_the_chances_behind_it() {
    let last = ran(
        Outcome::Hit(1),
        1,
        &[(1, 1), (2, 2)],
        &[(1, 2), (2, 4), (BATTER, 1)],
        &[],
        true,
    );
    assert_eq!(counts(&last), [(2, true, true, false)]);
}

#[test]
fn an_out_on_the_bases_is_one_that_he_risked() {
    // Out at home from second on a single: a chance too, against first and third with one out.
    let home = ran(
        Outcome::Hit(1),
        1,
        &[(2, 2)],
        &[(BATTER, 1)],
        &[(2, OutKind::Tag, 4)],
        false,
    );
    assert_eq!(counts(&home), [(2, true, false, true)]);
    assert_eq!(
        home[0].step,
        Some((EV_OOB, state(1, 0b101), Some(state(2, 0b001)), 0))
    );
    // The third out leaves no state after it.
    let third = ran(
        Outcome::Hit(1),
        2,
        &[(2, 2)],
        &[(BATTER, 1)],
        &[(2, OutKind::Tag, 4)],
        false,
    );
    assert_eq!(third[0].step, Some((EV_OOB, state(2, 0b101), None, 0)));
    // The batter who tries for two on a single.
    let stretch = ran(
        Outcome::Hit(1),
        0,
        &[],
        &[(BATTER, 1)],
        &[(BATTER, OutKind::Tag, 2)],
        false,
    );
    assert_eq!(counts(&stretch), [(BATTER, false, false, true)]);
    // The same on an error or a fielder's choice: against stopping at first.
    for reached in [Outcome::ReachedOnError, Outcome::FieldersChoice] {
        let gone = [(BATTER, OutKind::Tag, 2)];
        let on = ran(reached, 0, &[], &[(BATTER, 1)], &gone, false);
        assert_eq!(counts(&on), [(BATTER, false, false, true)]);
        let step = (EV_OOB, state(0, 0b001), Some(state(1, 0)), 0);
        assert_eq!(on[0].step, Some(step));
    }
    // After a caught fly the batter's own out comes first: against his base with one out.
    let fly = ran(
        Outcome::Out,
        0,
        &[(3, 3)],
        &[],
        &[(BATTER, OutKind::FlyOut, 0), (3, OutKind::Tag, 4)],
        false,
    );
    assert_eq!(counts(&fly), [(3, false, false, true)]);
    assert_eq!(
        fly[0].step,
        Some((EV_OOB, state(1, 0b100), Some(state(2, 0)), 0))
    );
    // Tagged at home on a ground ball that did not force him.
    let grounder = ran(
        Outcome::FieldersChoice,
        1,
        &[(3, 3)],
        &[(BATTER, 1)],
        &[(3, OutKind::Tag, 4)],
        false,
    );
    assert_eq!(counts(&grounder), [(3, false, false, true)]);
}

#[test]
fn a_force_and_the_batters_own_out_are_not_outs_on_the_bases() {
    let force = [(1, OutKind::Force, 2)];
    assert!(
        ran(
            Outcome::FieldersChoice,
            0,
            &[(1, 1)],
            &[(BATTER, 1)],
            &force,
            false
        )
        .is_empty()
    );
    let two = [(1, OutKind::Force, 2), (BATTER, OutKind::Force, 1)];
    assert!(ran(Outcome::Out, 0, &[(1, 1)], &[], &two, false).is_empty());
    let first = [(BATTER, OutKind::Force, 1)];
    assert!(ran(Outcome::Out, 0, &[(2, 2)], &[(2, 3)], &first, false).is_empty());
}
