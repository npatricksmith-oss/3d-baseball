//! Scoring decisions derived only from serialized play facts. No game state or RNG is used.

use bb_schema::ev;

/// Version of the scoring rules applied to logged evidence.
pub const SCORER_VERSION: u16 = 13;

/// Configurable rules-spec §10.1 threshold for an unsuccessful choice, seconds.
pub const DEFAULT_CHOICE_MARGIN_S: f64 = 0.15;
/// Provisional infield/outfield boundary, the same radial boundary as the live-play settle
/// rule (rules-spec §5.8): the edge of the infield dirt on the line through second base, 95 ft
/// beyond the pitcher's plate (155.5 ft = 47.40 m from home; 45 m before 2026-11-14).
pub const DEFAULT_OUTFIELD_RADIUS_M: f64 = 155.5 * 0.3048;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScorerOptions {
    pub choice_margin_s: f64,
    pub outfield_radius_m: f64,
}
impl Default for ScorerOptions {
    fn default() -> Self { Self { choice_margin_s: DEFAULT_CHOICE_MARGIN_S, outfield_radius_m: DEFAULT_OUTFIELD_RADIUS_M } }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Hit(u8), FieldersChoice, Out, Walk, HitByPitch, Strikeout, Undetermined,
    /// Explicitly recorded as reaching on error (9.12). Do not infer this from a late play.
    ReachedOnError,
    /// The batter reached only because a thrown ball left the field and bases were awarded
    /// by the engine. Not a hit. This is the seam for the error ruling (rules-spec
    /// §10.2, A17): once the sim has fielding errors the throw is ruled an error and this
    /// becomes reached on error. Until then it is an at-bat without a hit, and no error is
    /// charged.
    ReachedOnThrowAward,
}

impl Outcome {
    /// Safe at first on a batted ball, even if put out stretching a hit.
    pub fn reached_first(self) -> bool {
        matches!(
            self,
            Self::Hit(_) | Self::FieldersChoice | Self::ReachedOnError | Self::ReachedOnThrowAward
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayRuling {
    pub batter: u16,
    pub outcome: Outcome,
    /// Base the defense tried for on an unsuccessful choice, for the play caption.
    pub choice_base: Option<u8>,
    pub sacrifice_fly: bool,
    /// OBR 9.08(a)-(c).
    pub sacrifice_bunt: bool,
    pub rbi: u32,
    /// The batter grounded into a force or reverse-force double play (OBR 9.04(b)(1)): the
    /// ruling that takes his RBI away, and the one the statistics count as a GIDP.
    pub ground_double_play: bool,
}

impl PlayRuling {
    /// A sacrifice, which is no time at bat (OBR 9.02(a)(1)).
    pub fn sacrifice(&self) -> bool {
        self.sacrifice_fly || self.sacrifice_bunt
    }
}

/// Judge a completed plate appearance from a verified play record and pre-play outs.
/// The caller may use a different threshold for a future scorer version.
pub fn score_play(play: ev::PlayRecord<'_>, outs_before: u32, choice_margin_s: f64) -> Option<PlayRuling> {
    score_play_with_options(play, outs_before, ScorerOptions { choice_margin_s, ..Default::default() })
}

pub fn score_play_with_options(play: ev::PlayRecord<'_>, outs_before: u32, options: ScorerOptions) -> Option<PlayRuling> {
    let events = play.events()?;
    let pa = events.iter().find_map(|e| e.body_as_plate_appearance_ended())?;
    let batter = pa.batter();
    let run_ids: Vec<u16> = events.iter().filter_map(|e| e.body_as_run_scored()).map(|r| r.runner()).collect();
    let outs: Vec<_> = events.iter().filter_map(|e| e.body_as_runner_out()).collect();
    let evidence = events.iter().find_map(|e| e.body_as_scorer_evidence());
    // Evidence written before A12 lacks the runner list (the batter is always in it): its
    // flags read as "false", which must not be read as facts.
    let evidence = evidence.filter(|e| e.runners().is_some_and(|r| !r.is_empty()));
    let start_of = |id: u16| evidence.and_then(|e| e.runners()).and_then(|rs| rs.iter().find(|r| r.agent() == id)).map(|r| r.base());
    let flyout = outs.iter().any(|o| o.runner() == batter && o.kind() == ev::OutKind::FlyOut);
    let walk_off = events.iter().filter_map(|e| e.body_as_game_ended()).any(|g| g.reason() == ev::GameEndReason::WalkOff);
    let thrown_award = events.iter().filter_map(|e| e.body_as_ball_dead()).any(|d| d.reason() == ev::DeadBallReason::OutOfPlay);
    // A throw out of play: when the last throw left (rules-spec §10.2).
    let award_cutoff_s = if thrown_award { evidence.and_then(|e| e.throws()).and_then(|ts| ts.iter().map(|t| t.t_release()).reduce(f64::max)) } else { None };
    let before_throw = |t: f64| award_cutoff_s.is_none_or(|c| t <= c);
    let home_touch = |id: u16| evidence.and_then(|e| e.touches()).is_some_and(|ts| ts.iter().any(|t| t.runner() == id && t.base() == 4));
    // The batter's touch of first, or the throws and carries on a preceding runner while he was
    // still short of it.
    let first_touch = evidence.filter(|e| e.has_first_touch()).map(|e| e.first_touch_s());
    // Before touch times were logged, only an explicit safe advance establishes
    // the reach. The cause of an award or a reach on error is judged separately.
    let legacy_reach = evidence.is_none()
        && events
            .iter()
            .filter_map(|e| e.body_as_runner_advanced())
            .any(|a| {
                a.runner() == batter
                    && a.from_base() == 0
                    && a.to_base() > 0
                    && !matches!(a.cause(), ev::AdvanceCause::Award | ev::AdvanceCause::Error)
            });
    // Zero means unknown or a routine return. A destination alone cannot identify a
    // play on another runner (the batter can be trying for second himself).
    let preceding_target =
        |runner: u16| runner != 0 && runner != batter && start_of(runner).is_some_and(|b| b > 0);
    // A runner is forced when every base behind him is occupied at the pitch (the batter
    // becoming a runner forces him on).
    let forced_start = |id: u16| -> bool {
        match start_of(id) {
            Some(b @ 1..=3) => (1..b).all(|k| {
                evidence
                    .and_then(|e| e.runners())
                    .is_some_and(|rs| rs.iter().any(|r| r.base() == k))
            }),
            _ => false,
        }
    };
    let while_batter_short = |t: f64| first_touch.is_none_or(|ft| t < ft);

    // Errors ruled from the misplays in the log (9.12). A log from before they were recorded has
    // only the errors stored in it (steals and pickoffs).
    let errors = crate::errors::fielding_errors(play);
    let lost_out = |id: u16| {
        errors
            .iter()
            .find(|e| e.lost_out.is_some_and(|x| x.0 == id))
    };
    // The error that let the batter reach first. One that saves him at a later base leaves the
    // hit he had by then (9.06(b)).
    let kept_from_first =
        lost_out(batter).filter(|e| e.lost_out.is_some_and(|(_, base)| base <= 1));

    let batter_out_ev = events.iter().find_map(|e| {
        e.body_as_runner_out()
            .filter(|o| o.runner() == batter)
            .map(|o| (e.t(), o))
    });
    let batter_out = batter_out_ev.map(|(_, o)| o);
    let award = events
        .iter()
        .filter_map(|e| e.body_as_runner_advanced())
        .find(|a| a.runner() == batter && a.cause() == ev::AdvanceCause::Award);
    let missed_base = batter_out
        .filter(|o| o.kind() == ev::OutKind::Appeal)
        .map(|o| o.base());
    let batter_error = events
        .iter()
        .filter_map(|e| e.body_as_runner_advanced())
        .find(|a| a.runner() == batter && a.cause() == ev::AdvanceCause::Error);
    let reached_on_error = pa.result() == ev::PaResult::ReachedOnError
        || batter_error.is_some_and(|a| a.from_base() == 0)
        || (batter_error.is_none()
            && events
                .iter()
                .filter_map(|e| e.body_as_scorer_ruling())
                .any(|r| r.kind() == ev::RulingKind::Error && r.runner() == batter))
        || kept_from_first.is_some();
    let infield = evidence.is_some_and(|e| {
        e.has_handling()
            && (1..=6).contains(&(e.first_handler() & 0x7f))
            && (!e.has_secured() || (1..=6).contains(&(e.reference_fielder() & 0x7f)))
    });
    // 9.05(b)(1), (3): the same no-hit rule applies if the force or one-base
    // infield out was lost to an error. A later misplay giving extra bases is separate.
    let mut saved_runners = events
        .iter()
        .filter_map(|e| e.body_as_runner_advanced())
        .filter(|a| {
            a.cause() == ev::AdvanceCause::Error
                && preceding_target(a.runner())
                && start_of(a.runner()) == Some(a.from_base())
                && a.to_base() == a.from_base() + 1
        });
    let missed_out = saved_runners
        .clone()
        .any(|a| infield || forced_start(a.runner()))
        || errors.iter().any(|e| {
            e.lost_out.is_some_and(|(id, base)| {
                preceding_target(id)
                    && forced_start(id)
                    && start_of(id).is_some_and(|b| base == b + 1)
            })
        });
    let force_out = outs.iter().any(|o| {
        o.runner() != batter
            && (o.kind() == ev::OutKind::Force
                || (o.kind() == ev::OutKind::Appeal
                    && forced_start(o.runner())
                    && start_of(o.runner()).is_some_and(|b| o.base() == b + 1)))
    });
    let recorded_hit = match pa.result() {
        ev::PaResult::Single => Some(1),
        ev::PaResult::Double => Some(2),
        ev::PaResult::Triple => Some(3),
        _ => None,
    };
    let mut choice_base = None;
    // Even a pre-labelled hit or choice cannot override a putout or an error on the
    // way to first. Rejudge choices from the play, including split force-out records.
    let outcome = match pa.result() {
        // Existing game convention: passing a runner before the ball clears the fence or during
        // the trot leaves credit only for consecutive bases touched legally before the pass.
        ev::PaResult::HomeRun
            if batter_out_ev.is_some_and(|(_, o)| o.kind() == ev::OutKind::Passing) =>
        {
            let (out_t, out) = batter_out_ev.unwrap();
            let base_limit = if (1..=4).contains(&out.base()) {
                out.base()
            } else {
                4
            };
            match evidence.and_then(|e| e.touches()) {
                None => Outcome::Undetermined,
                Some(ts) => {
                    let legal = (1..base_limit)
                        .take_while(|&base| {
                            ts.iter().any(|t| {
                                t.runner() == batter
                                    && t.base() == base
                                    && (out_t <= 0.0 || t.t() <= out_t)
                            })
                        })
                        .count() as u8;
                    if legal == 0 {
                        Outcome::Out
                    } else {
                        Outcome::Hit(legal)
                    }
                }
            }
        }
        ev::PaResult::Walk | ev::PaResult::IntentionalWalk => Outcome::Walk,
        ev::PaResult::HitByPitch => Outcome::HitByPitch,
        ev::PaResult::Strikeout => Outcome::Strikeout,
        ev::PaResult::HomeRun => Outcome::Hit(4),
        ev::PaResult::Unknown
        | ev::PaResult::FieldersChoice
        | ev::PaResult::ForceOut
        | ev::PaResult::ReachedOnError
        | ev::PaResult::Single
        | ev::PaResult::Double
        | ev::PaResult::Triple => {
            if outs_before < 2 && flyout && !run_ids.is_empty() && evidence.is_none() {
                // Without the catch's place the scorer cannot tell a sacrifice fly (9.08(d)).
                Outcome::Undetermined
            } else if batter_out.is_some_and(|o| {
                (o.kind() != ev::OutKind::Tag && !matches!(missed_base, Some(2..=4)))
                    || evidence.is_some_and(|e| !e.has_first_touch())
            }) {
                // A tag or missed extra base can leave a hit. Old logs without touch data
                // must fall through to the recorded hit or an undetermined ruling.
                Outcome::Out
            } else if reached_on_error || missed_out {
                Outcome::ReachedOnError
            } else if force_out {
                // 9.05(b)(1)-(2), even for a ball through the infield. A third out before
                // first ends the play without a reach. A relay out on the batter is no FC.
                if batter_out.is_some() {
                    Outcome::Out
                } else if first_touch.is_some() || legacy_reach {
                    Outcome::FieldersChoice
                } else if thrown_award
                    && award.is_some_and(|a| a.from_base() == 0 && a.to_base() > 0)
                {
                    Outcome::ReachedOnThrowAward
                } else {
                    Outcome::Out
                }
            } else if pa.result() == ev::PaResult::ForceOut {
                Outcome::Out
            } else if outs.iter().any(|o| o.kind() == ev::OutKind::Interference) {
                // 9.05(b)(5): interference is not a play chosen on another runner.
                match evidence
                    .filter(|e| e.has_margin())
                    .map(|e| e.clean_play_margin_s())
                {
                    Some(m) if m < options.choice_margin_s => Outcome::Hit(1),
                    Some(_) => Outcome::Out,
                    None => Outcome::Undetermined,
                }
            } else if let Some(evidence) = evidence {
                let margin = evidence.has_margin().then(|| evidence.clean_play_margin_s());
                let last_throw = evidence.throws().and_then(|ts| ts.iter().max_by(|a, b| a.t_release().total_cmp(&b.t_release())));
                // Only a throw to first that left before he touched it can have supplied his arrival;
                // one after his touch (a return throw) leaves the hit he had earned and only awards.
                let first_throw_supplied_arrival = thrown_award
                    && last_throw.is_some_and(|t| {
                        t.base() == 1
                            && !preceding_target(t.runner())
                            && first_touch.is_none_or(|ft| t.t_release() <= ft)
                    });
                if let Some(a) = award.filter(|_| !thrown_award) {
                    // A ground-rule double.
                    Outcome::Hit(a.to_base().clamp(1, 4))
                } else if !evidence.has_first_touch() && !walk_off && !thrown_award {
                    // A third out can end the inning before first (9.02(g)).
                    Outcome::Out
                } else if first_throw_supplied_arrival && margin.is_none() {
                    Outcome::Undetermined
                } else if first_throw_supplied_arrival && margin.is_some_and(|m| m >= options.choice_margin_s) {
                    // 9.12(a)(1): the ordinary throw would have retired him; the bases are the
                    // thrower's (error ruling pending, A17).
                    Outcome::ReachedOnThrowAward
                } else {
                    // 9.05(b)(3) applies to a tag going one base or returning, not a
                    // baserunning out on an extra-base try, a pass or an unforced appeal.
                    let infield_out = infield
                        && outs.iter().any(|o| {
                            if o.kind() != ev::OutKind::Tag || o.runner() == batter {
                                return false;
                            }
                            let Some(start @ 1..=3) = start_of(o.runner()) else {
                                return false;
                            };
                            o.base() == start
                                || (o.base() == start + 1
                                    && !evidence.touches().is_some_and(|ts| {
                                        ts.iter().any(|t| {
                                            t.runner() == o.runner() && t.base() > start + 1
                                        })
                                    }))
                        });
                    // Only the initial play can be chosen instead of retiring the batter.
                    // A throw after trying first (or after he arrived) cannot erase a hit.
                    let throws = evidence
                        .throws()
                        .into_iter()
                        .flat_map(|ts| ts.iter())
                        .filter(|t| t.attempted_out())
                        .map(|t| (t.t_release(), t.runner(), t.base()));
                    let carries = evidence
                        .carries()
                        .into_iter()
                        .flat_map(|cs| cs.iter())
                        .map(|c| (c.t(), c.runner(), c.base()));
                    let attempt = throws.chain(carries).min_by(|a, b| a.0.total_cmp(&b.0));
                    let preceding = if infield_out {
                        PrecedingPlay::InfieldOneBaseOut
                    } else if attempt.is_some_and(|(t, runner, base)| {
                        // 9.05(b)(4): a later out elsewhere cannot rescue the initial attempt.
                        while_batter_short(t)
                            && preceding_target(runner)
                            && !outs
                                .iter()
                                .any(|o| o.runner() == runner && o.base() == base)
                    }) {
                        PrecedingPlay::UnsuccessfulAttempt
                    } else if outs.iter().any(|o| o.runner() != batter) {
                        PrecedingPlay::OtherOut
                    } else {
                        PrecedingPlay::None
                    };
                    match judge_hit(HitEvidence { preceding_play: preceding, reference_margin_s: margin }, options.choice_margin_s) {
                        HitDecision::FieldersChoice if batter_out.is_some() => Outcome::Out,
                        HitDecision::FieldersChoice => {
                            if preceding == PrecedingPlay::UnsuccessfulAttempt {
                                choice_base = attempt
                                    .map(|(_, _, base)| base)
                                    .filter(|b| (1..=4).contains(b));
                            }
                            Outcome::FieldersChoice
                        }
                        HitDecision::Undetermined => Outcome::Undetermined,
                        // A stored hit supplies its value only after checking 9.05(b).
                        HitDecision::Hit if let Some(bases) = recorded_hit => Outcome::Hit(bases),
                        HitDecision::Hit => {
                            let reached = events
                                .iter()
                                .filter_map(|e| e.body_as_runner_advanced())
                                .filter(|a| {
                                    a.runner() == batter
                                        && !matches!(
                                            a.cause(),
                                            ev::AdvanceCause::Award
                                                | ev::AdvanceCause::OnThrow
                                                | ev::AdvanceCause::Error
                                        )
                                })
                                .map(|a| a.to_base())
                                .max()
                                .unwrap_or(1);
                            // A runner put out stretching gets the last base he safely passed.
                            let before_out = outs.iter().filter(|o| o.runner() == batter && o.base() > 1).map(|o| o.base() - 1).max().unwrap_or(1);
                            let touched = evidence.touches().and_then(|ts| ts.iter().filter(|t| t.runner() == batter && before_throw(t.t())).map(|t| t.base()).max()).unwrap_or(1);
                            Outcome::Hit(reached.max(before_out).max(touched).clamp(1, 4))
                        }
                    }
                }
            } else if legacy_reach && pa.result() == ev::PaResult::FieldersChoice {
                // The old log can record a failed choice without a force or a throw time.
                if batter_out.is_some() {
                    Outcome::Out
                } else {
                    Outcome::FieldersChoice
                }
            } else {
                recorded_hit.map_or(Outcome::Undetermined, Outcome::Hit)
            }
        }
        _ => Outcome::Out,
    };
    // 9.06(d): cap even a recorded hit at the last consecutive legal touch.
    // Older logs without evidence can still supply a hit and the missed base.
    let outcome = match (outcome, missed_base) {
        (Outcome::Hit(bases), Some(missed)) => {
            let legal = (1..=bases)
                .take_while(|&base| {
                    base < missed
                        && evidence.is_none_or(|e| {
                            if base == 1 {
                                e.has_first_touch()
                            } else {
                                e.touches().is_some_and(|ts| {
                                    ts.iter().any(|t| t.runner() == batter && t.base() == base)
                                })
                            }
                        })
                })
                .count() as u8;
            if legal == 0 {
                Outcome::Out
            } else {
                Outcome::Hit(legal)
            }
        }
        _ => outcome,
    };
    // 9.06(b): limit stored and inferred hits alike.
    let outcome = match outcome {
        Outcome::Hit(mut bases) if pa.result() != ev::PaResult::HomeRun => {
            // A base chosen only after the throw is on the throw. A missing
            // goal (zero) tells us nothing about a recorded extra-base hit.
            let goals = evidence
                .and_then(|e| e.throws())
                .into_iter()
                .flat_map(|ts| ts.iter())
                .filter(|t| {
                    t.attempted_out() && preceding_target(t.runner()) && t.batter_goal() > 0
                })
                .map(|t| t.batter_goal());
            // Explicit advances also apply to logs without throw evidence.
            let extra = events
                .iter()
                .filter_map(|e| e.body_as_runner_advanced())
                .filter(|a| {
                    a.runner() == batter
                        && matches!(
                            a.cause(),
                            ev::AdvanceCause::OnThrow | ev::AdvanceCause::Error
                        )
                })
                .map(|a| a.from_base().max(1));
            let on_errors = errors
                .iter()
                .flat_map(|e| &e.advanced)
                .filter(|a| a.0 == batter)
                .map(|a| a.1.max(1));
            // He would have been out trying for this base.
            let stretching = errors
                .iter()
                .filter_map(|e| e.lost_out)
                .filter(|x| x.0 == batter && x.1 > 1)
                .map(|x| x.1 - 1);
            let on_errors = on_errors.chain(stretching);
            bases = goals.chain(extra).chain(on_errors).fold(bases, u8::min);
            // The two mandatory limits also apply if an error saved the runner.
            let putouts = outs.iter().map(|o| (o.runner(), o.base()));
            let saved = events
                .iter()
                .filter_map(|e| e.body_as_runner_advanced())
                .filter(|a| a.cause() == ev::AdvanceCause::Error)
                .map(|a| (a.runner(), a.to_base()))
                .chain(errors.iter().filter_map(|e| e.lost_out));
            for (runner, base) in putouts.chain(saved).filter(|(id, _)| *id != batter) {
                match base {
                    3 if start_of(runner) == Some(1) => bases = 1,
                    4 => bases = bases.min(2),
                    _ => {}
                }
            }
            // Existing walk-off limit. A home run over the fence counts in full.
            if walk_off && let Some(start @ 1..=3) = run_ids.last().and_then(|&id| start_of(id)) {
                bases = bases.min(4 - start);
            }
            Outcome::Hit(bases)
        }
        o => o,
    };
    // Runs that count. A run scored only because a thrown ball went out of play was given by
    // the award, not driven in, unless the batter's hit would have scored him anyway (9.04(a)(1)).
    let hit_bases = if let Outcome::Hit(k) = outcome { Some(k) } else { None };
    // 9.04(a)(1),(3): an error can save just one of several scoring runners.
    // A runner on third ordinarily scores on a hit before two outs, unless
    // the log shows the defense actually had a play on him at home.
    let aided_by_error = |id| {
        errors.iter().any(|e| e.helped(id))
            || events.iter().any(|e| {
                e.body_as_runner_advanced()
                    .is_some_and(|a| a.runner() == id && a.cause() == ev::AdvanceCause::Error)
                    || e.body_as_scorer_ruling()
                        .is_some_and(|r| r.runner() == id && r.kind() == ev::RulingKind::Error)
            })
    };
    let scores_anyway = |id| {
        outs_before < 2
            && start_of(id) == Some(3)
            && hit_bases.is_some()
            && !evidence.and_then(|e| e.throws()).is_some_and(|ts| {
                ts.iter()
                    .any(|t| t.attempted_out() && t.runner() == id && t.base() == 4)
            })
    };
    let credited: Vec<u16> = run_ids
        .iter()
        .copied()
        .filter(|&id| id != batter || outcome == Outcome::Hit(4))
        // 9.04: he scored on a wild pitch or a passed ball, not on what the batter did.
        .filter(|&id| {
            !events
                .iter()
                .filter_map(|e| e.body_as_runner_advanced())
                .any(|a| {
                    a.runner() == id
                        && matches!(
                            a.cause(),
                            ev::AdvanceCause::WildPitch | ev::AdvanceCause::PassedBall
                        )
                })
        })
        .filter(|&id| !aided_by_error(id) || scores_anyway(id))
        .filter(|&id| !thrown_award || home_touch(id) || hit_bases.is_some_and(|k| start_of(id).is_some_and(|b| b >= 1 && b + k >= 4)))
        .collect();
    // 9.08(d): a runner scored after a caught fly, fewer than two out, the ball handled by an
    // outfielder or an infielder running in the outfield, in fair or foul territory.
    let catcher = evidence.and_then(|e| if e.has_secured() { Some(e.reference_fielder()) } else if e.has_handling() { Some(e.first_handler()) } else { None });
    let by_outfielder = catcher.is_some_and(|f| (7..=9).contains(&(f & 0x7f)));
    let caught_in_outfield = evidence.and_then(|e| e.secured_at()).is_some_and(|p| p.x() * p.x() + p.y() * p.y() >= options.outfield_radius_m * options.outfield_radius_m);
    let sf = flyout && outs_before < 2 && !credited.is_empty() && (by_outfielder || caught_in_outfield);
    // 9.08(a)-(c): he gave himself up, a runner moved up, and no runner was put out or saved by
    // an error. On a play at a runner who beat it, or an error, the batter reaches first.
    let sacrifice_bunt = evidence.is_some_and(|e| e.bunt() == ev::Bunt::Sacrifice)
        && outs_before < 2
        && !flyout
        && (batter_out.is_some_and(|o| o.base() <= 1) && !matches!(outcome, Outcome::Hit(_))
            || matches!(outcome, Outcome::ReachedOnError | Outcome::FieldersChoice))
        && outs.iter().all(|o| o.runner() == batter)
        && errors
            .iter()
            .filter_map(|e| e.lost_out)
            .all(|(id, _)| id == batter)
        && (events
            .iter()
            .filter_map(|e| e.body_as_runner_advanced())
            .any(|a| a.runner() != batter)
            || run_ids.iter().any(|&id| id != batter));
    // 9.04(b)(1): no RBI when the batter grounds into a force or reverse-force double play.
    let ground_double_play = !flyout && !matches!(outcome, Outcome::Hit(_) | Outcome::Walk | Outcome::HitByPitch | Outcome::Strikeout)
        && outs.len() >= 2
        && outs.iter().any(|o| o.kind() == ev::OutKind::Force)
        && outs.iter().all(|o| {
            o.kind() == ev::OutKind::Force
                || (o.kind() == ev::OutKind::Tag
                    && forced_start(o.runner())
                    && start_of(o.runner()).is_some_and(|b| o.base() == b || o.base() == b + 1))
        });
    // Locate the missed play before counting outs. A later tag or force
    // cannot be the first leg of a double play that was already broken up.
    let throws_at = |runner, base| {
        evidence
            .and_then(|e| e.throws())
            .into_iter()
            .flat_map(|ts| ts.iter())
            .filter(move |t| t.attempted_out() && t.base() == base && t.runner() == runner)
            .map(|t| t.t_release())
    };
    let relay = throws_at(batter, 1).min_by(f64::total_cmp);
    let outs_before_error = |runner| {
        let ruled = lost_out(runner).map(|e| e.t);
        let stop = events.iter().position(|e| {
            e.body_as_runner_advanced()
                .is_some_and(|a| a.runner() == runner)
                || e.body_as_scorer_ruling()
                    .is_some_and(|r| r.kind() == ev::RulingKind::Error && r.runner() == runner)
        });
        let cutoff = if runner == batter {
            relay.or(first_touch)
        } else {
            start_of(runner).and_then(|b| throws_at(runner, b + 1).min_by(f64::total_cmp))
        };
        events
            .iter()
            .take(stop.filter(|_| ruled.is_none()).unwrap_or(events.len()))
            .filter_map(move |e| {
                let out = e.body_as_runner_out()?;
                if out.runner() == runner {
                    return None;
                }
                // Advances may be logged together at the end of the play.
                // For untimed outs, use the last attempt at this runner and
                // base so an earlier failed throw cannot move the out back.
                let at = if e.t() > 0.0 {
                    Some(e.t())
                } else {
                    let carries = evidence
                        .and_then(|ev| ev.carries())
                        .into_iter()
                        .flat_map(|cs| cs.iter())
                        .filter(|c| c.runner() == out.runner() && c.base() == out.base())
                        .map(|c| c.t());
                    throws_at(out.runner(), out.base())
                        .chain(carries)
                        .max_by(f64::total_cmp)
                };
                // A bare reached-on-error label supplies no ordering evidence.
                let prior = at
                    .zip(ruled.or(cutoff))
                    .map_or(stop.is_some(), |(time, miss)| time < miss);
                prior.then_some(out)
            })
    };
    // 9.04(b)(2): the force must precede the muff at first. Later outs
    // cannot change whether the catch would have completed a double play.
    let muffed_relay = reached_on_error
        && batter_error.is_none_or(|a| a.from_base() == 0)
        && outs_before_error(batter).any(|o| o.kind() == ev::OutKind::Force)
        && events
            .iter()
            .filter_map(|e| e.body_as_scorer_ruling())
            .any(|r| {
                if r.kind() != ev::RulingKind::Error || r.error_kind() != ev::ErrorKind::Catching {
                    return false;
                }
                // Some logs identify the beneficiary only on the advance. In that
                // case require a matching play at first as well as the error.
                (r.runner() == batter
                    || (r.runner() == 0 && batter_error.is_some() && relay.is_some()))
                    && relay.is_none_or(while_batter_short)
            })
        || kept_from_first.is_some_and(|e| e.kind == ev::ErrorKind::Catching)
            && outs_before_error(batter).any(|o| o.kind() == ev::OutKind::Force);
    // 9.04(a)(3): reconstruct the out at the missed play.
    let cost_third_out = |runner| outs_before + outs_before_error(runner).count() as u32 == 2;
    let lost_third_out = (reached_on_error && cost_third_out(batter))
        || saved_runners.any(|a| forced_start(a.runner()) && cost_third_out(a.runner()))
        || errors
            .iter()
            .filter_map(|e| e.lost_out)
            .any(|(id, _)| id != batter && forced_start(id) && cost_third_out(id));
    let rbi = if matches!(outcome, Outcome::Strikeout)
        || ground_double_play
        || muffed_relay
        || lost_third_out
    {
        0
    } else {
        credited.len() as u32
    };
    Some(PlayRuling {
        batter,
        outcome,
        choice_base,
        sacrifice_fly: sf,
        sacrifice_bunt,
        rbi,
        ground_double_play,
    })
}


/// The outcome of a play on a preceding runner, under OBR 9.05(b).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrecedingPlay {
    None,
    /// A preceding runner was forced out.
    ForceOut,
    /// An infielder handled the ball and retired a runner advancing one base or returning.
    InfieldOneBaseOut,
    /// The initial attempt failed, even if another out followed.
    UnsuccessfulAttempt,
    /// Another preceding-runner out, e.g. an outfielder retiring a runner taking extra bases.
    OtherOut,
}

/// Available evidence for a batter who reached first on a fair ball.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HitEvidence {
    pub preceding_play: PrecedingPlay,
    /// Runner arrival minus reference throw arrival; positive means the throw was earlier.
    /// `None` means the required counterfactual has not been recorded.
    pub reference_margin_s: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitDecision {
    Hit,
    FieldersChoice,
    /// The missing margin must not be silently interpreted as either a hit or a choice.
    Undetermined,
}

/// Apply the no-error part of OBR 9.05. The choice margin is supplied by the caller so the
/// rules-spec §10.1 parameter is configurable. Error rulings require a separate ordinary
/// effort/misplay check before this helper; the sim does not yet provide that evidence.
pub fn judge_hit(e: HitEvidence, choice_margin_s: f64) -> HitDecision {
    match e.preceding_play {
        PrecedingPlay::ForceOut | PrecedingPlay::InfieldOneBaseOut => HitDecision::FieldersChoice,
        PrecedingPlay::UnsuccessfulAttempt => match e.reference_margin_s.filter(|m| !m.is_nan()) {
            Some(margin) if margin >= choice_margin_s => HitDecision::FieldersChoice,
            Some(_) => HitDecision::Hit,
            None => HitDecision::Undetermined,
        },
        PrecedingPlay::None | PrecedingPlay::OtherOut => HitDecision::Hit,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // OBR 9.05(b)(1), (3): a force, and an infielder's putout of a runner trying to
    // advance one base, both deny the hit even when the batter would have beaten a throw.
    #[test]
    fn successful_force_or_infield_one_base_play_denies_hit() {
        for play in [PrecedingPlay::ForceOut, PrecedingPlay::InfieldOneBaseOut] {
            assert_eq!(judge_hit(HitEvidence { preceding_play: play, reference_margin_s: Some(-1.0) }, 0.15), HitDecision::FieldersChoice);
        }
    }

    // OBR 9.05(a)(6), (b)(4), with the spec's 0.15 s margin. A failed play on
    // another runner is a hit if an ordinary throw to first would not get the batter.
    #[test]
    fn failed_choice_uses_reference_throw_and_preserves_unknown() {
        let evidence = |margin| HitEvidence { preceding_play: PrecedingPlay::UnsuccessfulAttempt, reference_margin_s: margin };
        assert_eq!(judge_hit(evidence(Some(-0.20)), 0.15), HitDecision::Hit);
        assert_eq!(judge_hit(evidence(Some(0.15)), 0.15), HitDecision::FieldersChoice);
        assert_eq!(judge_hit(evidence(Some(0.20)), 0.25), HitDecision::Hit);
        assert_eq!(judge_hit(evidence(None), 0.15), HitDecision::Undetermined);
    }

    #[test]
    fn outfielder_retires_runner_taking_extra_base() {
        assert_eq!(judge_hit(HitEvidence { preceding_play: PrecedingPlay::OtherOut, reference_margin_s: None }, 0.15), HitDecision::Hit);
    }
}
