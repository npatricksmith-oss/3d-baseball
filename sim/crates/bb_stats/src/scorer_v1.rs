//! Frozen batting rules shared by scorers v1 and v2, solely for checking historical caches.
//! Keep the original hit values, choices, double plays and RBI here so that
//! verification can compare both player lines and the run environment to the logs.

use crate::scorer::{
    HitDecision, HitEvidence, Outcome, PlayRuling, PrecedingPlay, ScorerOptions, judge_hit,
};
use bb_schema::ev;

pub(super) fn score_play(play: ev::PlayRecord<'_>, outs_before: u32) -> Option<PlayRuling> {
    let options = ScorerOptions {
        choice_margin_s: 0.15,
        outfield_radius_m: 155.5 * 0.3048,
    };
    let events = play.events()?;
    let pa = events
        .iter()
        .find_map(|e| e.body_as_plate_appearance_ended())?;
    let batter = pa.batter();
    let run_ids: Vec<u16> = events
        .iter()
        .filter_map(|e| e.body_as_run_scored())
        .map(|r| r.runner())
        .collect();
    let outs: Vec<_> = events
        .iter()
        .filter_map(|e| e.body_as_runner_out())
        .collect();
    let evidence = events.iter().find_map(|e| e.body_as_scorer_evidence());
    // Evidence written before A12 lacks the runner list (the batter is always in it): its
    // flags read as "false", which must not be read as facts.
    let evidence = evidence.filter(|e| e.runners().is_some_and(|r| !r.is_empty()));
    let start_of = |id: u16| {
        evidence
            .and_then(|e| e.runners())
            .and_then(|rs| rs.iter().find(|r| r.agent() == id))
            .map(|r| r.base())
    };
    let flyout = outs
        .iter()
        .any(|o| o.runner() == batter && o.kind() == ev::OutKind::FlyOut);
    let walk_off = events
        .iter()
        .filter_map(|e| e.body_as_game_ended())
        .any(|g| g.reason() == ev::GameEndReason::WalkOff);
    let thrown_award = events
        .iter()
        .filter_map(|e| e.body_as_ball_dead())
        .any(|d| d.reason() == ev::DeadBallReason::OutOfPlay);
    // A throw out of play: when the last throw left (rules-spec §10.2).
    let award_cutoff_s = if thrown_award {
        evidence
            .and_then(|e| e.throws())
            .and_then(|ts| ts.iter().map(|t| t.t_release()).reduce(f64::max))
    } else {
        None
    };
    let before_throw = |t: f64| award_cutoff_s.is_none_or(|c| t <= c);
    let home_touch = |id: u16| {
        evidence
            .and_then(|e| e.touches())
            .is_some_and(|ts| ts.iter().any(|t| t.runner() == id && t.base() == 4))
    };
    // The batter's touch of first, or the throws and carries on a preceding runner while he was
    // still short of it.
    let first_touch = evidence
        .filter(|e| e.has_first_touch())
        .map(|e| e.first_touch_s());
    let preceding_target = |runner: u16, fallback_base: u8, base: u8| -> bool {
        if runner == 0 {
            base != fallback_base
        } else {
            runner != batter && start_of(runner).is_some_and(|b| b > 0)
        }
    };
    // A runner is forced when every base behind him is occupied at the pitch (the batter
    // becoming a runner forces him on).
    let forced_start = |id: u16| -> bool {
        match start_of(id) {
            Some(b) if b >= 1 => (1..b).all(|k| {
                evidence
                    .and_then(|e| e.runners())
                    .is_some_and(|rs| rs.iter().any(|r| r.base() == k))
            }),
            _ => false,
        }
    };
    let while_batter_short = |t: f64| first_touch.is_none_or(|ft| t < ft);

    // OBR 5.09(b)(9) with 9.05/9.06: a batter out for passing a preceding runner before the fly
    // cleared the fence is out and is not credited with a home run, but 9.06 credits him with
    // a hit for the last base he legally touched before the pass (first only: a single). Passing
    // before touching first earns no hit: an out. The runs that scored before the pass count.
    // The bases come from the evidence's touches; without them the scorer cannot say.
    let batter_passed = outs
        .iter()
        .any(|o| o.runner() == batter && o.kind() == ev::OutKind::Passing);
    let outcome = match pa.result() {
        ev::PaResult::HomeRun if batter_passed => match evidence.and_then(|e| e.touches()) {
            None => Outcome::Undetermined,
            Some(ts) => match ts
                .iter()
                .filter(|t| t.runner() == batter && (1..=3).contains(&t.base()))
                .map(|t| t.base())
                .max()
            {
                Some(b) => Outcome::Hit(b),
                None => Outcome::Out,
            },
        },
        ev::PaResult::Walk | ev::PaResult::IntentionalWalk => Outcome::Walk,
        ev::PaResult::HitByPitch => Outcome::HitByPitch,
        ev::PaResult::Strikeout => Outcome::Strikeout,
        ev::PaResult::HomeRun => Outcome::Hit(4),
        ev::PaResult::Single => Outcome::Hit(1),
        ev::PaResult::Double => Outcome::Hit(2),
        ev::PaResult::Triple => Outcome::Hit(3),
        ev::PaResult::FieldersChoice => Outcome::FieldersChoice,
        ev::PaResult::Unknown => {
            if outs_before < 2 && flyout && !run_ids.is_empty() && evidence.is_none() {
                // Without the catch's place the scorer cannot tell a sacrifice fly (9.08(d)).
                Outcome::Undetermined
            } else if flyout
                || outs.iter().any(|o| {
                    o.runner() == batter
                        && matches!(
                            o.kind(),
                            ev::OutKind::Force | ev::OutKind::Strikeout | ev::OutKind::Passing
                        )
                })
            {
                // A batter out for passing a preceding runner (5.09(b)(9)) never reached first
                // safely (9.05(a)(1)), whether the fly was caught after or not.
                Outcome::Out
            } else if let Some(evidence) = evidence {
                let award = events
                    .iter()
                    .filter_map(|e| e.body_as_runner_advanced())
                    .find(|a| a.runner() == batter && a.cause() == ev::AdvanceCause::Award);
                let margin = evidence
                    .has_margin()
                    .then(|| evidence.clean_play_margin_s());
                let last_throw = evidence.throws().and_then(|ts| {
                    ts.iter()
                        .max_by(|a, b| a.t_release().total_cmp(&b.t_release()))
                });
                // Only a throw to first that left before he touched it can have supplied his arrival;
                // one after his touch (a return throw) leaves the hit he had earned and only awards.
                let first_throw_supplied_arrival = thrown_award
                    && last_throw.is_some_and(|t| {
                        t.base() == 1 && first_touch.is_none_or(|ft| t.t_release() <= ft)
                    });
                if let Some(a) = award.filter(|_| !thrown_award) {
                    // A ground-rule double.
                    Outcome::Hit(a.to_base().clamp(1, 4))
                } else if !evidence.has_first_touch() && !walk_off && !thrown_award {
                    // A third out can end the inning before first (9.02(g)).
                    Outcome::Out
                } else if first_throw_supplied_arrival && margin.is_none() {
                    Outcome::Undetermined
                } else if first_throw_supplied_arrival
                    && margin.is_some_and(|m| m >= options.choice_margin_s)
                {
                    // 9.12(a)(1): the ordinary throw would have retired him; the bases are the
                    // thrower's (error ruling pending, A17).
                    Outcome::ReachedOnThrowAward
                } else {
                    let mut preceding = PrecedingPlay::None;
                    for o in outs.iter().filter(|o| o.runner() != batter) {
                        let start = start_of(o.runner());
                        let infield = evidence.has_handling()
                            && (1..=6).contains(&(evidence.first_handler() & 0x7f));
                        let one_or_return = start.is_some_and(|b| {
                            o.base() == b
                                || (o.base() == b + 1
                                    && !evidence.touches().is_some_and(|ts| {
                                        ts.iter()
                                            .any(|t| t.runner() == o.runner() && t.base() > b + 1)
                                    }))
                        });
                        let p = if o.kind() == ev::OutKind::Force {
                            PrecedingPlay::ForceOut
                        } else if o.kind() == ev::OutKind::Appeal
                            && start.is_some_and(|b| o.base() == b + 1)
                            && forced_start(o.runner())
                        {
                            // 9.05(b)(2): a runner forced by the batter becoming a runner, out for
                            // missing the first base to which he advanced.
                            PrecedingPlay::ForceOut
                        } else if infield && one_or_return {
                            PrecedingPlay::InfieldOneBaseOut
                        } else {
                            PrecedingPlay::OtherOut
                        };
                        if matches!(
                            p,
                            PrecedingPlay::ForceOut | PrecedingPlay::InfieldOneBaseOut
                        ) {
                            preceding = p;
                            break;
                        }
                        preceding = p;
                    }
                    // A play chosen on a runner ahead of the batter, made while he was still
                    // short of first (9.05(a)(6)); one meant for the batter-runner is no choice.
                    let attempt_throw = |t: ev::ScorerThrow| {
                        t.attempted_out()
                            && preceding_target(t.runner(), 1, t.base())
                            && while_batter_short(t.t_release())
                    };
                    let attempt_carry = |c: ev::ScorerCarry| {
                        preceding_target(c.runner(), 1, c.base()) && while_batter_short(c.t())
                    };
                    if preceding == PrecedingPlay::None
                        && (evidence
                            .throws()
                            .is_some_and(|ts| ts.iter().any(attempt_throw))
                            || evidence
                                .carries()
                                .is_some_and(|cs| cs.iter().any(attempt_carry)))
                    {
                        preceding = PrecedingPlay::UnsuccessfulAttempt;
                    }
                    match judge_hit(
                        HitEvidence {
                            preceding_play: preceding,
                            reference_margin_s: margin,
                        },
                        options.choice_margin_s,
                    ) {
                        HitDecision::FieldersChoice => Outcome::FieldersChoice,
                        HitDecision::Undetermined => Outcome::Undetermined,
                        HitDecision::Hit => {
                            let reached = events
                                .iter()
                                .filter_map(|e| e.body_as_runner_advanced())
                                .filter(|a| {
                                    a.runner() == batter && a.cause() != ev::AdvanceCause::Award
                                })
                                .map(|a| a.to_base())
                                .max()
                                .unwrap_or(1);
                            // A runner put out stretching gets the last base he safely passed.
                            let before_out = outs
                                .iter()
                                .filter(|o| o.runner() == batter && o.base() > 1)
                                .map(|o| o.base() - 1)
                                .max()
                                .unwrap_or(1);
                            let touched = evidence
                                .touches()
                                .and_then(|ts| {
                                    ts.iter()
                                        .filter(|t| t.runner() == batter && before_throw(t.t()))
                                        .map(|t| t.base())
                                        .max()
                                })
                                .unwrap_or(1);
                            let value = reached.max(before_out).max(touched).clamp(1, 4);
                            // Advancement begun only after an attempted play on a preceding
                            // runner is on that throw, even when he was already safe at first
                            // (9.06(b)). A goal already chosen at release stands.
                            let on_throw_cap = evidence.throws().and_then(|ts| {
                                ts.iter()
                                    .filter(|t| {
                                        t.attempted_out()
                                            && preceding_target(t.runner(), 1, t.base())
                                    })
                                    .map(|t| t.batter_goal().max(1))
                                    .min()
                            });
                            Outcome::Hit(on_throw_cap.map_or(value, |cap| value.min(cap)))
                        }
                    }
                }
            } else {
                Outcome::Undetermined
            }
        }
        _ => Outcome::Out,
    };
    // 9.06(f): a walk-off hit, however the record reached it, is worth the bases the runner who
    // scored the winning run advanced. A home run over the fence counts in full (9.06(g)).
    let outcome = match outcome {
        Outcome::Hit(k) if walk_off && pa.result() != ev::PaResult::HomeRun => {
            let cap = run_ids
                .last()
                .and_then(|&id| start_of(id))
                .filter(|&b| b >= 1)
                .map_or(k, |b| 4 - b);
            Outcome::Hit(k.min(cap))
        }
        o => o,
    };
    // Runs that count. A run scored only because a thrown ball went out of play was given by
    // the award, not driven in, unless the batter's hit would have scored him anyway (9.04(a)(1)).
    let hit_bases = if let Outcome::Hit(k) = outcome {
        Some(k)
    } else {
        None
    };
    let credited: Vec<u16> = run_ids
        .iter()
        .copied()
        .filter(|&id| id != batter || outcome == Outcome::Hit(4))
        .filter(|&id| {
            !thrown_award
                || home_touch(id)
                || hit_bases.is_some_and(|k| start_of(id).is_some_and(|b| b >= 1 && b + k >= 4))
        })
        .collect();
    // 9.08(d): a runner scored after a caught fly, fewer than two out, the ball handled by an
    // outfielder or an infielder running in the outfield, in fair or foul territory.
    let catcher = evidence.and_then(|e| {
        if e.has_secured() {
            Some(e.reference_fielder())
        } else if e.has_handling() {
            Some(e.first_handler())
        } else {
            None
        }
    });
    let by_outfielder = catcher.is_some_and(|f| (7..=9).contains(&(f & 0x7f)));
    let caught_in_outfield = evidence.and_then(|e| e.secured_at()).is_some_and(|p| {
        p.x() * p.x() + p.y() * p.y() >= options.outfield_radius_m * options.outfield_radius_m
    });
    let sf =
        flyout && outs_before < 2 && !credited.is_empty() && (by_outfielder || caught_in_outfield);
    // 9.04(b)(1): no RBI when the batter grounds into a force or reverse-force double play.
    let ground_double_play = !flyout
        && !matches!(
            outcome,
            Outcome::Hit(_) | Outcome::Walk | Outcome::HitByPitch | Outcome::Strikeout
        )
        && outs.len() >= 2
        && outs.iter().any(|o| o.kind() == ev::OutKind::Force)
        && outs.iter().all(|o| {
            o.kind() == ev::OutKind::Force || (o.runner() != batter && forced_start(o.runner()))
        });
    let rbi = if matches!(outcome, Outcome::Strikeout) || ground_double_play {
        0
    } else {
        credited.len() as u32
    };
    Some(PlayRuling {
        batter,
        outcome,
        choice_base: None,
        sacrifice_fly: sf,
        sacrifice_bunt: false,
        rbi,
        ground_double_play,
    })
}
