//! Event-log evidence must reproduce physical facts captured during the live play.
use bb_game::game::Game;
use bb_rules::Input;
use bb_schema::log;

#[test]
fn live_contacts_and_throws_survive_log_round_trip() {
    let mut checked = 0;
    let mut margins = 0;
    let mut throws = 0;
    for seed in [0, 1, 7, 42] {
        let mut game = Game::new(seed, true);
        let mut steps = Vec::new();
        while let Some(step) = game.step_pitch() { steps.push(step); }
        let result = game.finish();
        let log = log::read(&result.log).unwrap();
        for step in &steps {
            let play = log.plays[step.log_index];
            let Some(e) = play.events().unwrap().iter().find_map(|e| e.body_as_scorer_evidence()) else { continue };
            checked += 1;
            let touch = step.facts.iter().find_map(|f| match f { Input::BaseTouched { t, agent, base: 1, holding_ball: false } if *agent == e.batter() => Some(*t), _ => None });
            assert_eq!(e.has_first_touch(), touch.is_some());
            if let Some(t) = touch { assert_eq!(e.first_touch_s(), t); }
            let secured = step.facts.iter().find_map(|f| match f { Input::GloveSecured { t, fielder, x, y } => Some((*t, *fielder, *x, *y)), _ => None });
            assert_eq!(e.has_secured(), secured.is_some());
            if let Some((t, player, x, y)) = secured {
                assert_eq!((e.secured_s(), e.reference_fielder()), (t, player));
                let at = e.secured_at().unwrap(); assert_eq!((at.x(), at.y()), (x, y));
                assert!(e.has_handling()); assert!(e.handling_s() <= t);
            }
            // The batter's arrival is his touch, or his estimated one when the play ended before it.
            assert!(!(e.has_batter_eta() && touch.is_some()));
            if e.has_batter_eta() { assert!(e.batter_eta_s() > 0.0 && e.batter_eta_s().is_finite()); }
            if e.has_margin() { assert!((touch.is_some() || e.has_batter_eta()) && secured.is_some()); assert!(!e.clean_play_margin_s().is_nan()); margins += 1; }
            let released: Vec<_> = e.throws().unwrap().iter().map(|t| {
                let (origin, target) = (t.origin().unwrap(), t.target().unwrap());
                assert!(origin.x().is_finite() && origin.y().is_finite() && origin.z().is_finite());
                assert!(target.x().is_finite() && target.y().is_finite());
                (t.t_release(), t.thrower())
            }).collect();
            assert_eq!(released, step.viz.released);
            throws += released.len();
            assert!(e.runners().unwrap().iter().any(|r| r.agent() == e.batter() && r.base() == 0));
        }
    }
    assert!(checked > 100 && margins > 20 && throws > 50, "{checked} plays {margins} margins {throws} throws");
}

/// OBR 9.09 and 9.10: every out names one man for the putout, from the side in the field, and
/// each man who helped once. The catcher has the putout of a strikeout (9.09(b)(1)), or the assist
/// when he drops the third strike and throws the batter out at first.
#[test]
fn every_out_names_who_made_it() {
    let (mut outs, mut helped, mut strikeouts) = (0, 0, 0);
    for seed in [0, 1, 7, 42] {
        let result = bb_game::game::simulate_game(seed);
        for play in log::read(&result.log).unwrap().plays {
            for out in play
                .events()
                .unwrap()
                .iter()
                .filter_map(|e| e.body_as_runner_out())
            {
                outs += 1;
                let fields = |agent: u16| (1..=9).contains(&(agent & 127));
                assert!(fields(out.putout()), "seed {seed}: no putout");
                let mut assists: Vec<u16> = out
                    .assists()
                    .map(|a| a.iter().collect())
                    .unwrap_or_default();
                let all = assists.len();
                assert!(assists.iter().all(|a| fields(*a)), "seed {seed}");
                assists.sort_unstable();
                assists.dedup();
                assert_eq!(
                    assists.len(),
                    all,
                    "seed {seed}: one assist for each man on one out"
                );
                helped += usize::from(all > 0);
                if out.kind() == bb_schema::ev::OutKind::Strikeout {
                    strikeouts += 1;
                    let (by, helpers) = (
                        out.putout() & 127,
                        assists.iter().map(|a| a & 127).collect::<Vec<_>>(),
                    );
                    assert!(
                        (by == 2 && all == 0) || (by == 3 && helpers == [2]),
                        "seed {seed}: putout {by}, assists {helpers:?}"
                    );
                }
            }
        }
    }
    assert!(outs >= 4 * 51 && helped > 0 && strikeouts > 0);
}
