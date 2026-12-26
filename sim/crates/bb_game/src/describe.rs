//! One line a viewer can read for each pitch: the call, and what happened if the plate
//! appearance ended. Built only from the pitch record, the rules events, and the facts of
//! the play. Timeline captions use the scorer's log-backed ruling; callers without a
//! persisted ruling can describe the outs but cannot infer a choice from a tag.

use bb_rules::{AgentId, Event, Input, OutKind, PaResult};

use crate::credits::{PlayCredits, Teller, base_name};
use crate::pa::Call;
use crate::roster::Rosters;

const POSITION: [&str; 9] = ["the pitcher", "the catcher", "first", "second", "third", "short", "left", "center", "right"];

/// Where the ball was first fielded, as a phrase ("to short", "to left").
fn fielded_to(facts: &[Input]) -> Option<String> {
    let pos = facts.iter().find_map(|f| if let Input::GloveSecured { fielder, .. } = f { Some((fielder & 0x7F) as usize) } else { None })?;
    POSITION.get(pos.checked_sub(1)?).map(|p| format!("to {p}"))
}

fn runs_phrase(n: usize) -> String {
    match n {
        0 => String::new(),
        1 => ", 1 run scores".to_string(),
        n => format!(", {n} runs score"),
    }
}

/// Describe one pitch. `launch_deg` is the batted ball's launch angle, if it was hit. With
/// the game's rosters, a line that ends a plate appearance starts with the batter's family
/// name ("Ramirez: Single to left"; family names are unique in a game, data-formats §2.4).
pub fn describe(call: Call, launch_deg: Option<f64>, events: &[Event], facts: &[Input], rosters: Option<&Rosters>) -> String {
    describe_scored(call, launch_deg, events, facts, rosters, None)
}

/// As `describe`, but use the ruling reconstructed from this play's event log.
pub fn describe_scored(call: Call, launch_deg: Option<f64>, events: &[Event], facts: &[Input], rosters: Option<&Rosters>, ruling: Option<bb_stats::scorer::PlayRuling>) -> String {
    describe_credited(call, launch_deg, events, facts, rosters, ruling, None)
}

/// As `describe_scored`, and with the scorer's credits it names the men: who made each out on
/// the bases, who made an error and what it gave the runners (issue #275).
pub fn describe_credited(call: Call, launch_deg: Option<f64>, events: &[Event], facts: &[Input], rosters: Option<&Rosters>, ruling: Option<bb_stats::scorer::PlayRuling>, credits: Option<&PlayCredits>) -> String {
    let runs = events.iter().filter(|e| matches!(e, Event::RunScored { .. })).count();
    let outs: Vec<(AgentId, OutKind, u8)> = events.iter().filter_map(|e| if let Event::RunnerOut { runner, kind, base } = e { Some((*runner, *kind, *base)) } else { None }).collect();
    let ended = events.iter().find_map(|e| if let Event::PlateAppearanceEnded { batter, result } = e { Some((*batter, *result)) } else { None });
    let Some((batter, result)) = ended else {
        // The plate appearance goes on (or a foul with two strikes). The pitch's own call
        // guesses fair or foul from where the ball first lands; the rules decide it on the
        // field, so a ball that lands fair and rolls foul before a base is a foul (owner's
        // play, seed 3647 play 20, captioned "In play").
        if events.iter().any(|e| matches!(e, Event::FairFoulDecided { fair: false })) {
            // A foul fly that should have been caught (OBR 9.12(a)(2)).
            let dropped = credits.zip(rosters).and_then(|(c, rosters)| {
                let e = c.errors.iter().find(|e| e.lost_out.is_some())?;
                Some(format!("Foul, error{}", crate::credits::by(e.fielder, rosters)))
            });
            return dropped.unwrap_or_else(|| "Foul".to_string());
        }
        return match call {
            Call::Ball => "Ball",
            Call::CalledStrike => "Called strike",
            Call::SwingingStrike | Call::FoulTip => "Swinging strike",
            Call::Foul => "Foul",
            Call::InPlay => "In play",
            Call::HitByPitch => "Hit by pitch",
        }
        .to_string();
    };
    let teller = credits
        .zip(rosters)
        .map(|(credits, rosters)| Teller { credits, rosters, events, batter });
    let mut all_named = false;
    let line = match result {
        PaResult::Strikeout => {
            let base = if call == Call::CalledStrike {
                "Strikeout looking"
            } else {
                "Strikeout swinging"
            };
            let reached = events.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner, from: 0, to: 1, .. } if *runner == batter));
            let thrown_out = outs
                .iter()
                .any(|(r, k, b)| *r == batter && *k == OutKind::Strikeout && *b == 1);
            if reached {
                format!("{base}, reaches on uncaught third strike")
            } else if thrown_out {
                format!("{base}, out at first")
            } else {
                base.to_string()
            }
        }
        PaResult::Walk => "Walk".to_string(),
        PaResult::IntentionalWalk => "Intentional walk".to_string(),
        PaResult::HitByPitch => "Hit by pitch".to_string(),
        PaResult::HomeRun => "Home run".to_string(),
        PaResult::BattedBall => {
            let la = launch_deg.unwrap_or(0.0);
            let to = fielded_to(facts).map(|t| format!(" {t}")).unwrap_or_default();
            let batter_putout = outs.iter().find(|(r, _, _)| *r == batter);
            let batter_out = batter_putout.map(|x| x.1);
            use bb_stats::scorer::Outcome;
            let outcome = ruling.map(|r| r.outcome);
            let force = outs
                .iter()
                .find(|(r, k, _)| *r != batter && *k == OutKind::Force)
                .map(|o| base_name(o.2));
            let thrown = events.iter().any(|e| {
                matches!(
                    e,
                    Event::BallDead {
                        reason: bb_rules::DeadBall::OutOfPlay
                    }
                )
            });
            let (reached, hit) = match outcome {
                Some(o) => (o.reached_first(), matches!(o, Outcome::Hit(_))),
                None => {
                    let safe = crate::game::reached_first(batter, events, facts);
                    (
                        safe,
                        safe && !thrown && !outs.iter().any(|(r, _, _)| *r != batter),
                    )
                }
            };
            let multi = match outs.len() {
                2 => "Double play: ",
                3 => "Triple play: ",
                _ => "",
            };
            // The error that the line itself names; the others follow it.
            let named = teller
                .as_ref()
                .filter(|_| outcome == Some(Outcome::ReachedOnError))
                .and_then(|t| t.reached_on());
            let runner_outs = |told| teller.map(|t| t.runners_out(told)).unwrap_or_default();
            let told = match batter_out {
                Some(OutKind::FlyOut) if ruling.is_some_and(|r| r.sacrifice_fly) => format!("{multi}{}{to}", if multi.is_empty() { "Sacrifice fly" } else { "sacrifice fly" }),
                Some(OutKind::FlyOut) => {
                    let kind = if la > 50.0 { "Pop out" } else if la < 20.0 { "Line out" } else { "Fly out" };
                    format!("{multi}{}{to}", if multi.is_empty() { kind.to_string() } else { kind.to_lowercase() })
                }
                Some(OutKind::InfieldFly) => format!("{multi}{}{to}, not caught", if multi.is_empty() { "Infield fly" } else { "infield fly" }),
                Some(OutKind::Tag) if !hit && events.iter().any(|e| matches!(e, Event::RunnerPassed { runner, .. } if *runner == batter)) => {
                    let how = teller.and_then(|t| t.passing(batter));
                    format!("{multi}Batter {}", how.as_deref().unwrap_or("out for passing another runner"))
                }
                Some(OutKind::Tag) if !hit && let Some(at) = force
                    && let Some((_, _, base @ 2..=4)) = batter_putout
                    && (reached || crate::game::reached_first(batter, events, facts)
                        || events.iter().any(|e| matches!(e, Event::RunnerAdvanced { runner, from: 0, to: 1.., .. } if *runner == batter))) =>
                    format!("{multi}force out at {at} on a ball hit{to}, batter safe at first then tagged out trying for {}", base_name(*base)),
                Some(_) if !hit => format!("{multi}{}{to}", if multi.is_empty() { "Ground out" } else { "ground out" }),
                _ if hit => {
                    // A later advance on the throw does not increase the hit's value.
                    let bases = match outcome {
                        Some(Outcome::Hit(bases)) => bases,
                        _ => events.iter().filter_map(|e| if let Event::RunnerAdvanced { runner, to, .. } = e { (*runner == batter).then_some(*to) } else { None }).max().unwrap_or(1),
                    };
                    let ground_rule = events.iter().any(|e| matches!(e, Event::BallDead { reason: bb_rules::DeadBall::GroundRuleDouble }));
                    let name = match bases {
                        2 if ground_rule => "Ground-rule double",
                        2 => "Double",
                        3 => "Triple",
                        4 => "Inside-the-park home run",
                        _ => "Single",
                    };
                    // Every out on the bases, said: the batter's, and each runner's.
                    let runners_out = outs.iter().filter(|(r, _, _)| *r != batter).count();
                    let batter_part = match batter_out {
                        Some(_) if let Some(how) = teller.and_then(|t| t.passing(batter)) => format!(", batter {how}"),
                        Some(_) => ", batter out stretching".to_string(),
                        None => String::new(),
                    };
                    let runner_part = match runners_out { _ if teller.is_some() => runner_outs(None), 0 => String::new(), 1 => ", runner out on the bases".to_string(), n => format!(", {n} runners out on the bases") };
                    let helped = teller.is_some_and(|t| t.batter_helped());
                    let advance = events.iter().filter(|_| !helped).filter_map(|e| match e {
                        Event::RunnerAdvanced { runner, to, cause: bb_rules::AdvanceCause::OnPlay, .. }
                            if *runner == batter && *to > bases => Some(*to),
                        _ => None,
                    }).max().map(|b| format!(", batter takes {} on the throw", base_name(b))).unwrap_or_default();
                    format!("{name}{to}{advance}{batter_part}{runner_part}")
                }
                _ if let Some((t, e)) = teller.zip(named) => {
                    // A ball he should have fielded says where it was hit.
                    let hit_to = if e.kind == bb_schema::ev::ErrorKind::Fielding { String::new() } else { format!(" (ball hit{to})") };
                    format!("{multi}Reached on {}{hit_to}{}", t.error(e), runner_outs(None))
                }
                _ if outcome == Some(Outcome::ReachedOnError) => format!("{multi}Reached on an error (ball hit{to})"),
                _ if outcome == Some(Outcome::ReachedOnThrowAward) || (outcome.is_none() && thrown && reached) =>
                    format!("{multi}Reached on a throw out of play, bases awarded (ball hit{to})"),
                // Name the force first. Only say the batter reached when he actually did.
                _ if let Some(at) = force => {
                    let safe = if reached { ", batter safe at first" } else { "" };
                    let forced = outs.iter().find(|(r, k, _)| *r != batter && *k == OutKind::Force).map(|o| o.0);
                    format!("{multi}Force out at {at} on a ball hit{to}{}{safe}", runner_outs(forced))
                }
                _ if outcome == Some(Outcome::FieldersChoice) => {
                    let play = match outs.first() {
                        Some(_) if teller.is_some() => runner_outs(None).trim_start_matches(", ").to_string(),
                        Some((_, OutKind::Appeal, base)) => format!("runner out on appeal at {}", base_name(*base)),
                        Some((_, _, base)) => format!("runner tagged out at {}", base_name(*base)),
                        None if let Some(tried) = teller.zip(ruling.and_then(|r| r.choice_base)).and_then(|(t, base)| t.attempt(base)) =>
                            format!("{tried}, everyone safe"),
                        None => {
                            let at = ruling.and_then(|r| r.choice_base).map(|b| format!(" at {}", base_name(b))).unwrap_or_default();
                            format!("play on another runner{at}, everyone safe")
                        }
                    };
                    format!("{multi}Ball hit{to}, {play} (fielder's choice)")
                }
                _ => match outs.first() {
                    Some(_) if teller.is_some() => format!("{multi}Ball hit{to}{}", runner_outs(None)),
                    Some((_, _, base)) => format!("{multi}Ball hit{to}, runner tagged out at {}", base_name(*base)),
                    None => format!("{multi}Ball hit{to}"),
                },
            };
            let (given, scored) = teller.map(|t| t.given(named)).unwrap_or_default();
            // Every run is told of by the scorer's name already.
            all_named = runs > 0 && scored == runs;
            told + &given
        }
    };
    let who = rosters.and_then(|r| r.player(batter)).map(|p| format!("{}: ", p.family)).unwrap_or_default();
    format!("{who}{line}{}", runs_phrase(if all_named { 0 } else { runs }))
}

#[cfg(test)]
mod tests {
    use super::*;

    const B: AgentId = 3;
    const R: AgentId = 5;
    fn ended(result: PaResult) -> Event {
        Event::PlateAppearanceEnded { batter: B, result }
    }
    fn out(runner: AgentId, kind: OutKind) -> Event {
        Event::RunnerOut { runner, base: 1, kind }
    }
    fn by(pos: u16) -> Input {
        Input::GloveSecured { t: 1.0, fielder: 0x0180 | pos, x: 0.0, y: 30.0 }
    }
    fn first(t: f64) -> Input {
        Input::BaseTouched { t, agent: B, base: 1, holding_ball: false }
    }

    #[test]
    fn caption_uses_log_scorer_when_provisional_classifier_disagrees() {
        let events = [
            Event::RunnerOut {
                runner: R,
                base: 3,
                kind: OutKind::Tag,
            },
            Event::RunnerAdvanced {
                runner: B,
                from: 0,
                to: 1,
                cause: bb_rules::AdvanceCause::OnPlay,
            },
            ended(PaResult::BattedBall),
        ];
        let ruling = bb_stats::scorer::PlayRuling {
            batter: B,
            outcome: bb_stats::scorer::Outcome::Hit(1),
            choice_base: None,
            sacrifice_fly: false,
            rbi: 0,
            ground_double_play: false,
        };
        assert_eq!(
            describe_scored(
                Call::InPlay,
                Some(5.0),
                &events,
                &[by(6), first(4.3)],
                None,
                Some(ruling)
            ),
            "Single to short, runner out on the bases"
        );
    }

    #[test]
    fn only_a_scored_choice_calls_a_choice() {
        use bb_stats::scorer::{Outcome, PlayRuling};
        let advance = |to| Event::RunnerAdvanced {
            runner: B,
            from: 0,
            to,
            cause: bb_rules::AdvanceCause::OnPlay,
        };
        let caption = |outcome, events: &[Event]| {
            let r = PlayRuling {
                batter: B,
                outcome,
                choice_base: Some(2),
                sacrifice_fly: false,
                rbi: 0,
                ground_double_play: false,
            };
            describe_scored(
                Call::InPlay,
                Some(5.0),
                events,
                &[by(6), first(4.2)],
                None,
                Some(r),
            )
        };
        let end = ended(PaResult::BattedBall);
        let safe = [advance(1), end.clone()];
        assert_eq!(
            caption(Outcome::FieldersChoice, &safe),
            "Ball hit to short, play on another runner at second, everyone safe (fielder's choice)"
        );
        assert_eq!(
            caption(Outcome::ReachedOnError, &safe),
            "Reached on an error (ball hit to short)"
        );
        assert_eq!(
            caption(Outcome::Hit(1), &[advance(2), end.clone()]),
            "Single to short, batter takes second on the throw"
        );
        let tag = [out(R, OutKind::Tag), advance(1), end.clone()];
        assert_eq!(
            caption(Outcome::FieldersChoice, &tag),
            "Ball hit to short, runner tagged out at first (fielder's choice)"
        );
        for result in [Outcome::Undetermined, Outcome::Out] {
            assert_eq!(
                caption(result, &tag),
                "Ball hit to short, runner tagged out at first"
            );
        }
        assert_eq!(
            describe(Call::InPlay, None, &tag, &[by(6), first(4.2)], None),
            "Ball hit to short, runner tagged out at first"
        );
        let force = Event::RunnerOut {
            runner: R,
            base: 2,
            kind: OutKind::Force,
        };
        assert_eq!(
            caption(
                Outcome::FieldersChoice,
                &[force.clone(), advance(1), end.clone()]
            ),
            "Force out at second on a ball hit to short, batter safe at first"
        );
        assert_eq!(
            caption(Outcome::Out, &[force, end]),
            "Force out at second on a ball hit to short"
        );
    }

    #[test]
    fn a_force_then_a_tag_stretching_names_both_outs_and_the_safe_touch() {
        let events = [
            Event::RunnerOut {
                runner: R,
                base: 2,
                kind: OutKind::Force,
            },
            Event::RunnerOut {
                runner: B,
                base: 2,
                kind: OutKind::Tag,
            },
            ended(PaResult::BattedBall),
        ];
        let ruling = bb_stats::scorer::PlayRuling {
            batter: B,
            outcome: bb_stats::scorer::Outcome::Out,
            choice_base: None,
            sacrifice_fly: false,
            rbi: 0,
            ground_double_play: false,
        };
        assert_eq!(
            describe_scored(
                Call::InPlay,
                None,
                &events,
                &[by(6), first(4.2)],
                None,
                Some(ruling)
            ),
            "Double play: force out at second on a ball hit to short, batter safe at first then tagged out trying for second"
        );
    }

    // The expected strings are how a radio announcer would call each play.
    #[test]
    fn plays_read_the_way_they_are_called() {
        assert_eq!(describe(Call::Ball, None, &[], &[], None), "Ball");
        assert_eq!(describe(Call::Foul, Some(40.0), &[], &[], None), "Foul");
        // Landed fair, rolled foul before the bag: the rules' call, not the landing guess.
        let rolled_foul = [Event::FairFoulDecided { fair: false }, Event::PitchResult { call: bb_rules::PitchCall::Foul, balls: 0, strikes: 1 }];
        assert_eq!(describe(Call::InPlay, Some(-8.0), &rolled_foul, &[], None), "Foul");
        assert_eq!(
            describe(
                Call::CalledStrike,
                None,
                &[
                    Event::RunnerOut {
                        runner: B,
                        base: 0,
                        kind: OutKind::Strikeout
                    },
                    ended(PaResult::Strikeout)
                ],
                &[],
                None
            ),
            "Strikeout looking"
        );
        assert_eq!(
            describe(
                Call::SwingingStrike,
                None,
                &[
                    Event::RunnerOut {
                        runner: B,
                        base: 0,
                        kind: OutKind::Strikeout
                    },
                    ended(PaResult::Strikeout)
                ],
                &[],
                None
            ),
            "Strikeout swinging"
        );
        assert_eq!(
            describe(
                Call::SwingingStrike,
                None,
                &[
                    ended(PaResult::Strikeout),
                    Event::RunnerAdvanced {
                        runner: B,
                        from: 0,
                        to: 1,
                        cause: bb_rules::AdvanceCause::OnPlay
                    }
                ],
                &[],
                None
            ),
            "Strikeout swinging, reaches on uncaught third strike"
        );
        assert_eq!(
            describe(
                Call::SwingingStrike,
                None,
                &[
                    ended(PaResult::Strikeout),
                    Event::RunnerOut {
                        runner: B,
                        base: 1,
                        kind: OutKind::Strikeout
                    }
                ],
                &[],
                None
            ),
            "Strikeout swinging, out at first"
        );
        assert_eq!(describe(Call::Ball, None, &[ended(PaResult::Walk)], &[], None), "Walk");
        assert_eq!(describe(Call::InPlay, Some(-5.0), &[out(B, OutKind::Force), ended(PaResult::BattedBall)], &[by(6)], None), "Ground out to short");
        assert_eq!(describe(Call::InPlay, Some(32.0), &[out(B, OutKind::FlyOut), ended(PaResult::BattedBall)], &[by(8)], None), "Fly out to center");
        assert_eq!(describe(Call::InPlay, Some(65.0), &[out(B, OutKind::FlyOut), ended(PaResult::BattedBall)], &[by(4)], None), "Pop out to second");
        assert_eq!(describe(Call::InPlay, Some(12.0), &[out(B, OutKind::FlyOut), ended(PaResult::BattedBall)], &[by(5)], None), "Line out to third");
        let dropped = [out(B, OutKind::InfieldFly), ended(PaResult::BattedBall)];
        assert_eq!(
            describe(Call::InPlay, Some(70.0), &dropped, &[by(6)], None),
            "Infield fly to short, not caught"
        );
        // A sacrifice fly.
        assert_eq!(
            describe(
                Call::InPlay,
                Some(30.0),
                &[
                    out(B, OutKind::FlyOut),
                    Event::RunScored { runner: R },
                    ended(PaResult::BattedBall)
                ],
                &[by(9)],
                None
            ),
            "Fly out to right, 1 run scores"
        );
        let adv = |to| Event::RunnerAdvanced {
            runner: B,
            from: 0,
            to,
            cause: bb_rules::AdvanceCause::OnPlay,
        };
        assert_eq!(
            describe(
                Call::InPlay,
                Some(15.0),
                &[adv(1), ended(PaResult::BattedBall)],
                &[first(4.2), by(7)],
                None
            ),
            "Single to left"
        );
        assert_eq!(
            describe(
                Call::InPlay,
                Some(18.0),
                &[
                    adv(2),
                    Event::RunScored { runner: R },
                    Event::RunScored { runner: 6 },
                    ended(PaResult::BattedBall)
                ],
                &[first(4.2), by(8)],
                None
            ),
            "Double to center, 2 runs score"
        );
        assert_eq!(
            describe(
                Call::InPlay,
                Some(-3.0),
                &[
                    out(R, OutKind::Force),
                    out(B, OutKind::Force),
                    ended(PaResult::BattedBall)
                ],
                &[by(6)],
                None
            ),
            "Double play: ground out to short"
        );
        assert_eq!(
            describe(
                Call::InPlay,
                Some(-3.0),
                &[
                    Event::RunnerOut {
                        runner: R,
                        base: 2,
                        kind: OutKind::Force
                    },
                    adv(1),
                    ended(PaResult::BattedBall)
                ],
                &[by(6), first(4.3)],
                None
            ),
            "Force out at second on a ball hit to short, batter safe at first"
        );
        // The third out made on another runner before the batter reached first: a force at
        // second, or (seed 7475 play 26) a tag on the runner from third at home.
        assert_eq!(
            describe(
                Call::InPlay,
                Some(-50.0),
                &[out(R, OutKind::Force), ended(PaResult::BattedBall)],
                &[by(1)],
                None
            ),
            "Force out at first on a ball hit to the pitcher"
        );
        assert_eq!(
            describe(
                Call::InPlay,
                Some(-54.0),
                &[
                    Event::RunnerOut {
                        runner: R,
                        base: 4,
                        kind: OutKind::Tag
                    },
                    ended(PaResult::BattedBall)
                ],
                &[by(1)],
                None
            ),
            "Ball hit to the pitcher, runner tagged out at home"
        );
        // Bases awarded on a throw out of play are not a hit.
        let thrown = bb_stats::scorer::PlayRuling {
            batter: B,
            outcome: bb_stats::scorer::Outcome::ReachedOnThrowAward,
            choice_base: None,
            sacrifice_fly: false,
            rbi: 0,
            ground_double_play: false,
        };
        let awarded = Event::RunnerAdvanced {
            runner: B,
            from: 0,
            to: 2,
            cause: bb_rules::AdvanceCause::Award,
        };
        assert_eq!(
            describe_scored(
                Call::InPlay,
                Some(-3.0),
                &[awarded, ended(PaResult::BattedBall)],
                &[by(6)],
                None,
                Some(thrown)
            ),
            "Reached on a throw out of play, bases awarded (ball hit to short)"
        );
        // A walk-off that ends the game before the batter reaches first: nobody was put out.
        assert_eq!(describe(Call::InPlay, Some(5.0), &[Event::RunScored { runner: R }, ended(PaResult::BattedBall)], &[by(6)], None), "Ball hit to short, 1 run scores");
        // The review's cases (P3-1): a sacrifice fly, two outs on the bases on a hit, a ground-rule double.
        let sf = bb_stats::scorer::PlayRuling {
            batter: B,
            outcome: bb_stats::scorer::Outcome::Out,
            choice_base: None,
            sacrifice_fly: true,
            rbi: 1,
            ground_double_play: false,
        };
        assert_eq!(
            describe_scored(
                Call::InPlay,
                Some(30.0),
                &[
                    out(B, OutKind::FlyOut),
                    Event::RunScored { runner: R },
                    ended(PaResult::BattedBall)
                ],
                &[by(9)],
                None,
                Some(sf)
            ),
            "Sacrifice fly to right, 1 run scores"
        );
        let single = bb_stats::scorer::PlayRuling {
            batter: B,
            outcome: bb_stats::scorer::Outcome::Hit(1),
            choice_base: None,
            sacrifice_fly: false,
            rbi: 0,
            ground_double_play: false,
        };
        let adv1 = Event::RunnerAdvanced {
            runner: B,
            from: 0,
            to: 1,
            cause: bb_rules::AdvanceCause::OnPlay,
        };
        assert_eq!(
            describe_scored(
                Call::InPlay,
                Some(15.0),
                &[
                    adv1.clone(),
                    out(R, OutKind::Tag),
                    out(6, OutKind::Tag),
                    ended(PaResult::BattedBall)
                ],
                &[first(4.2), by(7)],
                None,
                Some(single)
            ),
            "Single to left, 2 runners out on the bases"
        );
        let adv2 = Event::RunnerAdvanced {
            runner: B,
            from: 0,
            to: 2,
            cause: bb_rules::AdvanceCause::Award,
        };
        let double = bb_stats::scorer::PlayRuling {
            batter: B,
            outcome: bb_stats::scorer::Outcome::Hit(2),
            choice_base: None,
            sacrifice_fly: false,
            rbi: 0,
            ground_double_play: false,
        };
        assert_eq!(
            describe_scored(
                Call::InPlay,
                Some(15.0),
                &[
                    Event::BallDead {
                        reason: bb_rules::DeadBall::GroundRuleDouble
                    },
                    adv2,
                    ended(PaResult::BattedBall)
                ],
                &[first(4.2), by(8)],
                None,
                Some(double)
            ),
            "Ground-rule double to center"
        );
        assert_eq!(
            describe(
                Call::InPlay,
                Some(28.0),
                &[ended(PaResult::HomeRun), Event::RunScored { runner: B }],
                &[],
                None
            ),
            "Home run, 1 run scores"
        );
    }

    fn man(position: u8, slot: u8, given: &'static str, family: &'static str) -> crate::roster::Player {
        let mut p = Rosters::generate(1).teams[0].players[0].clone();
        (p.position, p.batting_order, p.given, p.family) = (position, slot, given, family);
        p
    }

    /// The visitors bat: Adams on second, Baker on first, Cole at the plate. At home Diaz is at
    /// short, Ellis at second, Ford at first and Grant in left.
    fn named() -> Rosters {
        let mut rosters = Rosters::generate(1);
        for team in &mut rosters.teams {
            for p in team.players.iter_mut().chain(&mut team.dh).chain(&mut team.extra) {
                p.family = "Other";
            }
        }
        for (side, position, player) in [
            (0, 4, man(4, 1, "Al", "Adams")),
            (0, 5, man(5, 2, "Bo", "Baker")),
            (0, 6, man(6, 3, "Cy", "Cole")),
            (1, 6, man(6, 1, "Dan", "Diaz")),
            (1, 4, man(4, 2, "Ed", "Ellis")),
            (1, 3, man(3, 3, "Flo", "Ford")),
            (1, 7, man(7, 4, "Gus", "Grant")),
        ] {
            let team = &mut rosters.teams[side];
            for p in team.players.iter_mut().filter(|p| p.batting_order == player.batting_order) {
                p.batting_order = 90;
            }
            team.players[position - 1] = player;
        }
        rosters
    }
    const ADAMS: AgentId = 1;
    const BAKER: AgentId = 2;
    const COLE: AgentId = 3;
    const ELLIS: AgentId = 0x184;
    const DIAZ: AgentId = 0x186;
    const FORD: AgentId = 0x183;
    const GRANT: AgentId = 0x187;

    fn told(outcome: bb_stats::scorer::Outcome, base: Option<u8>, events: &[Event], credits: &PlayCredits) -> String {
        let ruling = bb_stats::scorer::PlayRuling { batter: COLE, outcome, choice_base: base, sacrifice_fly: false, rbi: 0, ground_double_play: false };
        let mut events = events.to_vec();
        events.push(ended(PaResult::BattedBall));
        let facts = [Input::GloveSecured { t: 1.0, fielder: DIAZ, x: 0.0, y: 30.0 }, first(4.2)];
        describe_credited(Call::InPlay, Some(5.0), &events, &facts, Some(&named()), Some(ruling), Some(credits))
    }
    fn went(runner: AgentId, from: u8, to: u8) -> Event {
        Event::RunnerAdvanced { runner, from, to, cause: bb_rules::AdvanceCause::OnPlay }
    }
    fn credit(runner: AgentId, assists: &[AgentId], putout: AgentId) -> crate::scorekeeping::OutCredit {
        crate::scorekeeping::OutCredit { runner, t: 2.0, putout, assists: assists.to_vec() }
    }
    fn error(fielder: AgentId, kind: bb_schema::ev::ErrorKind, lost_out: Option<(AgentId, u8)>, advanced: &[(AgentId, u8, u8)]) -> bb_stats::errors::FieldingError {
        bb_stats::errors::FieldingError { fielder, kind, t: 1.5, lost_out, advanced: advanced.to_vec() }
    }

    #[test]
    fn a_choice_names_the_runner_and_the_men_who_got_him() {
        use bb_stats::scorer::Outcome::FieldersChoice;
        let force = Event::RunnerOut { runner: BAKER, base: 2, kind: OutKind::Force };
        let by_two = PlayCredits { outs: vec![credit(BAKER, &[DIAZ], ELLIS)], ..Default::default() };
        assert_eq!(
            told(FieldersChoice, None, &[force.clone(), went(COLE, 0, 1)], &by_two),
            "Cole: Force out at second on a ball hit to short, Baker out, Diaz to Ellis, batter safe at first"
        );
        let alone = PlayCredits { outs: vec![credit(BAKER, &[], DIAZ)], ..Default::default() };
        assert_eq!(
            told(FieldersChoice, None, &[force, went(COLE, 0, 1)], &alone),
            "Cole: Force out at second on a ball hit to short, Baker out, Diaz unassisted, batter safe at first"
        );
        let tag = Event::RunnerOut { runner: ADAMS, base: 3, kind: OutKind::Tag };
        // A rundown: the man who made the tag had thrown the ball before.
        let rundown = PlayCredits { outs: vec![credit(ADAMS, &[DIAZ, ELLIS], DIAZ)], ..Default::default() };
        assert_eq!(
            told(FieldersChoice, None, &[tag, went(COLE, 0, 1)], &rundown),
            "Cole: Ball hit to short, Adams tagged out at third, Ellis to Diaz (fielder's choice)"
        );
        let missed = PlayCredits { attempt: Some((1.8, DIAZ, BAKER, 2)), ..Default::default() };
        assert_eq!(
            told(FieldersChoice, Some(2), &[went(COLE, 0, 1), went(BAKER, 1, 2)], &missed),
            "Cole: Ball hit to short, Diaz tries for Baker at second, everyone safe (fielder's choice)"
        );
    }

    #[test]
    fn passing_names_the_runner_ahead() {
        use bb_stats::scorer::Outcome;
        let passed = |runner, ahead, base| [Event::RunnerPassed { runner, passed: ahead }, Event::RunnerOut { runner, base, kind: OutKind::Tag }];
        let none = PlayCredits::default();
        assert_eq!(told(Outcome::Out, None, &passed(COLE, BAKER, 1), &none), "Cole: Batter out for passing Baker");
        assert_eq!(told(Outcome::Hit(1), None, &passed(COLE, BAKER, 2), &none), "Cole: Single to short, batter out for passing Baker");
        assert_eq!(
            told(Outcome::Hit(1), None, &passed(BAKER, ADAMS, 3), &none),
            "Cole: Single to short, Baker out for passing Adams"
        );
    }

    #[test]
    fn an_error_names_the_man_and_what_it_gave() {
        use bb_schema::ev::ErrorKind as Kind;
        const CATCHING: Kind = Kind::Catching;
        const FIELDING: Kind = Kind::Fielding;
        const THROWING: Kind = Kind::Throwing;
        use bb_stats::scorer::Outcome;
        let with = |errors| PlayCredits { errors, ..Default::default() };
        let safe = [went(COLE, 0, 1)];
        let wild = with(vec![error(DIAZ, THROWING, Some((COLE, 1)), &[(COLE, 1, 2), (ADAMS, 3, 4)])]);
        assert_eq!(
            told(Outcome::ReachedOnError, None, &[went(COLE, 0, 2), went(ADAMS, 2, 4), Event::RunScored { runner: ADAMS }], &wild),
            "Cole: Reached on a throwing error by shortstop Diaz (ball hit to short), batter takes second and Adams scores"
        );
        assert_eq!(
            told(Outcome::ReachedOnError, None, &safe, &with(vec![error(DIAZ, FIELDING, Some((COLE, 1)), &[])])),
            "Cole: Reached on a fielding error by shortstop Diaz"
        );
        assert_eq!(
            told(Outcome::ReachedOnError, None, &safe, &with(vec![error(FORD, CATCHING, Some((COLE, 1)), &[])])),
            "Cole: Reached on a missed catch error by first baseman Ford (ball hit to short)"
        );
        // The batter is on because the force of another man was lost.
        assert_eq!(
            told(Outcome::ReachedOnError, None, &[went(COLE, 0, 1), went(BAKER, 1, 2)], &with(vec![error(DIAZ, THROWING, Some((BAKER, 2)), &[])])),
            "Cole: Reached on a throwing error by shortstop Diaz (ball hit to short), Baker safe at second"
        );
        // On a hit, the base that the error gave is not told of twice.
        assert_eq!(
            told(Outcome::Hit(1), None, &[went(COLE, 0, 2)], &with(vec![error(GRANT, FIELDING, None, &[(COLE, 1, 2)])])),
            "Cole: Single to short, batter takes second on a fielding error by left fielder Grant"
        );
        // No ruling and no plate appearance: a foul fly that fell out of his glove.
        let foul = [Event::FairFoulDecided { fair: false }];
        let drop = with(vec![error(FORD, FIELDING, Some((COLE, 0)), &[])]);
        assert_eq!(
            describe_credited(Call::Foul, Some(60.0), &foul, &[], Some(&named()), None, Some(&drop)),
            "Foul, error by first baseman Ford"
        );
    }

    #[test]
    fn men_with_the_same_family_name_get_their_initials() {
        let mut rosters = named();
        rosters.teams[1].players[3].family = "Diaz";
        assert_eq!(crate::credits::by(DIAZ, &rosters), " by shortstop D. Diaz");
        assert_eq!(crate::credits::by(ELLIS, &rosters), " by second baseman E. Diaz");
        assert_eq!(crate::credits::by(FORD, &rosters), " by first baseman Ford");
    }
}
