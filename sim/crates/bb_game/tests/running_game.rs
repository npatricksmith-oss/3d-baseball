//! Watches the same decisions, log and timeline used by exhibitions.
use bb_agents::running::OnThePitch::{Go, Shuffle};
use bb_game::{game::Game, running_game::LeadRead, spec::average_spec, timeline};
use bb_rules::{Event, Half};
use bb_schema::tl::{MarkerKind, PlayTimeline};

#[test]
fn only_an_earlier_tag_retires_a_runner_and_the_batter_keeps_his_turn() {
    let mut g = Game::new(4, false);
    g.st.bases[0] = Some(9);
    g.st.balls = 2;
    g.st.strikes = 1;
    let slot = g.st.next_up;
    for tag in [1.2, 1.0, f64::INFINITY] {
        assert!(bb_rules::pickoff(&mut g.st, 9, 1, 1.0, tag).is_empty());
        assert_eq!(g.st.bases[0], Some(9));
    }
    assert_eq!(bb_rules::pickoff(&mut g.st, 9, 1, 1.0, 0.99).len(), 1);
    assert_eq!((g.st.balls, g.st.strikes, g.st.outs), (2, 1, 1));
    g.st.bases[1] = Some(8);
    g.st.outs = 2;
    let events = bb_rules::pickoff(&mut g.st, 8, 2, 1.2, 1.1);
    assert_eq!(g.st.half, Half::Bottom);
    assert_eq!(g.st.next_up, slot);
    assert!(
        !events
            .iter()
            .any(|e| matches!(e, Event::PlateAppearanceEnded { .. }))
    );
}

#[test]
fn early_normal_and_overextended_leads_use_the_same_throw_and_different_dives() {
    for base in 1..=3 {
        let run = |distance_m, early, outward_mps| {
            let mut g = Game::new(7, true);
            g.st.bases[base - 1] = Some(9);
            let p = g.throw_over(Some(LeadRead {
                runner: 9,
                distance_m,
                outward_mps,
                early,
            }));
            assert_eq!(g.staff(1).on_mound().pitches, 0);
            if let Some(ref pick) = p {
                let bytes = timeline::encode_pickoff(pick, &g.st);
                let tl = flatbuffers::root::<PlayTimeline>(&bytes).unwrap();
                assert!(tl.telemetry().is_none());
                let markers = tl.markers().unwrap();
                for k in [MarkerKind::ThrowRelease, MarkerKind::Catch, MarkerKind::Tag] {
                    assert!(markers.iter().any(|m| m.kind() == k));
                }
                assert!(
                    pick.race.t_release < pick.race.t_receive
                        && pick.race.t_receive < pick.race.t_tag
                );
                assert_eq!(pick.safe, pick.race.t_touch <= pick.race.t_tag);
            }
            p
        };
        let normal = bb_agents::running::PRIMARY_LEAD_M[base];
        assert!(run(normal, false, 0.0).is_none());
        let back = run(normal, true, 0.0).unwrap();
        // Even the man at third, who can see the cover coming,
        // cannot reverse a running start halfway down the line.
        let out = run(normal + 4.0, true, 3.0).unwrap();
        assert!(back.safe && !out.safe);
        assert_eq!(back.race.ball, out.race.ball);
        assert!(back.dive.touched && !out.dive.touched);
        assert_eq!(back.base as usize, base);
    }
}

#[test]
fn speed_delivery_exchange_arm_and_occupied_bases_change_the_plan() {
    let moves = |speed, delivery, transfer, arm, bases| {
        let mut spec = average_spec(20);
        spec.teams[1].fielders[0].delivery_s = delivery;
        spec.teams[1].fielders[1].fielder.transfer = transfer;
        spec.teams[1].fielders[1].fielder.arm = arm;
        for p in &mut spec.teams[0].fielders {
            p.run_speed = speed;
        }
        let mut g = Game::from_spec(20, true, &spec).unwrap();
        g.st.bases = bases;
        g.pitch_moves()
    };
    let first = [Some(8), None, None];
    assert_eq!(moves(7.0, 0.85, 0.65, 40.0, first)[1], Shuffle);
    assert_eq!(moves(9.6, 1.25, 1.1, 31.0, first)[1], Go);
    assert_eq!(
        moves(9.6, 1.25, 1.1, 31.0, [Some(8), Some(9), Some(7)])[1],
        Shuffle
    );
    assert_eq!(
        &moves(9.6, 1.25, 1.2, 29.0, [Some(8), Some(9), None])[1..3],
        &[Go, Go]
    );
    for (delivery, transfer, arm) in [(0.8, 0.93, 35.6), (0.98, 0.6, 35.6), (0.98, 0.93, 44.0)] {
        assert_eq!(moves(8.2, delivery, transfer, arm, first)[1], Shuffle);
    }
}

#[test]
fn recovering_a_low_or_high_pitch_costs_exchange_time() {
    let delay = |z, bounce| bb_game::steal::recovery_s(bb_math::Vec3::new(0.0, 0.0, z), bounce);
    assert_eq!(delay(0.9, false), 0.0);
    assert!(delay(1.6, false) > delay(1.1, false));
    assert!(delay(0.1, true) > delay(0.1, false));
}

#[test]
fn running_totals_agree_with_both_readers_and_throws_are_not_pitches() {
    let mut g = Game::new(0, true);
    while let Some(step) = g.step_pitch() {
        let d = &step.viz.delivery;
        assert_eq!(d.set.is_none(), d.leads.is_empty());
        if let Some(set) = d.set {
            assert!(set < d.first_move && d.first_move > -1.5);
            for f in &step.facts {
                if let bb_rules::Input::BaseLeft { t, .. } = f {
                    assert!(*t >= d.first_move);
                }
            }
        } else {
            assert_eq!(d.first_move, -2.30);
        }
    }
    let r = g.finish();
    let b = bb_stats::box_score(&r.log).unwrap();
    let book = bb_stats::game::game_book(&r.log).unwrap();
    assert_eq!(
        b.teams.iter().map(|t| t.pitches_seen).sum::<u32>(),
        r.pitches
    );
    assert_eq!(
        b.teams.iter().map(|t| t.picked_off).sum::<u32>(),
        r.pickoffs.iter().filter(|p| !p.safe).count() as u32
    );
    for side in 0..2 {
        let t = &b.teams[side];
        let bat = book.sides[side].batting_total();
        let pit = book.sides[1 - side].pitching_total();
        assert_eq!((t.sb, t.cs, t.picked_off), (bat.sb, bat.cs, bat.picked_off));
        assert_eq!((t.sb, t.cs, t.picked_off), (pit.sb, pit.cs, pit.pickoffs));
    }
}

#[test]
fn with_two_strikes_a_runner_with_time_to_spare_delays_his_break() {
    let start = |strikes| {
        let mut spec = average_spec(20);
        spec.teams[1].fielders[0].delivery_s = 1.25;
        spec.teams[1].fielders[1].fielder.transfer = 1.2;
        for p in &mut spec.teams[0].fielders {
            p.run_speed = 9.6;
        }
        let mut g = Game::from_spec(20, true, &spec).unwrap();
        g.st.bases[0] = Some(8);
        g.st.strikes = strikes;
        let step = g.step_pitch().unwrap();
        step.facts.iter().find_map(|f| match f {
            bb_rules::Input::BaseLeft { agent: 8, t, .. } => Some(*t),
            _ => None,
        }).unwrap()
    };
    assert!((start(2) - start(0) - 0.30).abs() < 1e-6);
}
