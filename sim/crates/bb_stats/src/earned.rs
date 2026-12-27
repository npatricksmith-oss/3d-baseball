//! Earned and unearned runs (OBR 9.16(a)–(i), rules-spec §10.6): each half-inning is played
//! again on paper without its errors.
//!
//! The paper inning has its own outs and its own runners. A man who should have been out is out
//! in it: he is not on base there, and an out he makes later is not a second one. A man who took
//! a base on an error is a base (or more) behind there, and moves up only as far as the plays
//! after it carry him; "the pitcher is given the benefit of the doubt". He may score there later
//! than he did, or never. A run is earned when its man scores before the paper inning's third
//! out. A relief pitcher gets no benefit from errors made before he came in (9.16(i)), so the
//! runs of his own men are judged on a paper inning in which those errors were not errors.
//! (Not followed here: a walk charged to the pitcher who left in the middle of it, 9.16(h). It
//! only matters with an error in the same inning.)

use std::collections::{BTreeMap, BTreeSet};

use bb_schema::ev::{self, AdvanceCause, EventBody};

use crate::errors::{FieldingError, fielding_errors};
use crate::scorer::{Outcome, PlayRuling};
use crate::{RunCharges, scorer::ScorerOptions};

/// One record of a half-inning, as the paper inning needs it.
struct Step {
    /// Its index in the log.
    index: usize,
    /// Which of the half-inning's pitchers threw it: 0 the first.
    stint: usize,
    errors: Vec<FieldingError>,
    ruling: Option<PlayRuling>,
    /// Each runner who moved: (id, from, to without the steps an error gave him).
    moves: Vec<(u16, u8, u8)>,
    outs: Vec<u16>,
    runs: Vec<u16>,
    walked: bool,
    /// The batter reached on an error that the log does not explain with a misplay (a log from
    /// before they were recorded: a throw out of play).
    on_error: bool,
    /// Where each man who moved really ended up.
    ends: BTreeMap<u16, u8>,
}

/// The runs that were not earned: (index of the play in the log, runner).
pub(crate) type Unearned = BTreeSet<(usize, u16)>;

pub(crate) fn unearned_runs(plays: &[ev::PlayRecord<'_>], options: ScorerOptions) -> Unearned {
    let mut unearned = Unearned::new();
    let mut half: Vec<Step> = Vec::new();
    let (mut stint, mut outs) = (0, 0);
    for (index, play) in plays.iter().enumerate() {
        let Some(events) = play.events() else {
            continue;
        };
        let changed = events
            .iter()
            .filter_map(|e| e.body_as_substitution())
            .any(|s| s.is_pitching_change() && s.position().0 == 1);
        // A change before the half's first pitch is its first pitcher.
        if changed && !half.is_empty() {
            stint += 1;
        }
        let ruling = crate::scorer::score_play_with_options(*play, outs, options);
        let step = Step::read(index, stint, *play, ruling);
        outs += step.outs.len() as u32;
        half.push(step);
        if events
            .iter()
            .any(|e| e.body_type() == EventBody::HalfInningEnded)
        {
            close(&half, &mut unearned);
            half.clear();
            (stint, outs) = (0, 0);
        }
    }
    close(&half, &mut unearned);
    unearned
}

/// Judge the runs of one half-inning.
fn close(half: &[Step], unearned: &mut Unearned) {
    // Most have no error in them.
    let clean = |s: &Step| {
        s.errors.is_empty() && s.moves.iter().all(|m| m.2 == s.reached(m.0)) && !s.on_error
    };
    if half.iter().all(clean) {
        return;
    }
    let owner = owners(half);
    let stints = half.last().map_or(0, |s| s.stint);
    for stint in 0..=stints {
        let earned = paper(half, stint);
        for s in half {
            for &r in &s.runs {
                if owner.get(&(s.index, r)) == Some(&stint) && !earned.contains(&(s.index, r)) {
                    unearned.insert((s.index, r));
                }
            }
        }
    }
}

/// The pitcher (his stint in this half) charged with each run (9.16(g)).
fn owners(half: &[Step]) -> BTreeMap<(usize, u16), usize> {
    let mut charged = RunCharges::default();
    let mut owner = BTreeMap::new();
    for s in half {
        charged.replace_on_choice_of(&s.outs, s.ruling);
        for m in s.moves.iter().filter(|m| m.1 == 0) {
            charged.reach(m.0, (0, s.stint));
        }
        for r in &s.outs {
            charged.remove(*r);
        }
        for r in &s.runs {
            let by = charged.remove(*r).map_or(s.stint, |x| x.1);
            owner.insert((s.index, *r), by);
        }
    }
    owner
}

/// A man in the paper inning.
#[derive(Clone, Copy)]
struct Man {
    /// The run he really scored: the play, and his id then. An id bats again.
    scored: Option<(usize, u16)>,
    id: u16,
    /// The base he really has.
    at: u8,
    /// The base he has on paper; `None`: he is out on paper.
    paper: Option<u8>,
}

/// Play the half again without the errors made from `stint` on; the runs that score in it.
fn paper(half: &[Step], stint: usize) -> BTreeSet<(usize, u16)> {
    let mut earned = BTreeSet::new();
    let mut men: Vec<Man> = Vec::new();
    // Outs on paper, and the outs really made.
    let (mut outs, mut real) = (0, 0);
    // The batter whose foul fly was dropped is out already.
    let mut gone = false;
    for s in half {
        let errors: &[FieldingError] = if s.stint >= stint { &s.errors } else { &[] };
        let before = outs;
        let batter = s.ruling.map(|r| r.batter);
        let on = |men: &[Man], id: u16| men.iter().position(|m| m.id == id && m.scored.is_none());
        // Outs that errors cost. A man already out on paper is not out twice.
        let mut missed = 0;
        for (id, _) in errors.iter().filter_map(|e| e.lost_out) {
            match on(&men, id) {
                Some(k) => missed += men[k].paper.take().is_some() as u32,
                None if !gone => {
                    missed += 1;
                    gone = true;
                }
                None => {}
            }
        }
        // An error the log names no lost out for.
        if s.stint >= stint && s.on_error && !gone {
            missed += 1;
            gone = true;
        }
        // Outs that were made. A batter safe on a choice that retired only men who are out on
        // paper would have been the out himself.
        let ghosts = |men: &[Man], id: u16| on(men, id).is_some_and(|k| men[k].paper.is_none());
        let choice = s
            .ruling
            .is_some_and(|r| r.outcome == Outcome::FieldersChoice);
        if choice && !s.outs.is_empty() && s.outs.iter().all(|&id| ghosts(&men, id)) && !gone {
            missed += 1;
            gone = true;
        }
        for &id in &s.outs {
            match on(&men, id) {
                Some(k) => outs += men.remove(k).paper.is_some() as u32,
                None => outs += !(gone && batter == Some(id)) as u32,
            }
        }
        outs += missed;
        real += s.outs.len();
        // Once it has its third out on paper nobody moves up any more. The rules have settled
        // which runs of the play count when its third out was really the third.
        let open = before < 3 && (outs < 3 || (real >= 3 && missed == 0));
        let hit = match s.ruling.map(|r| r.outcome) {
            Some(Outcome::Hit(k)) => k,
            _ => 0,
        };
        let reach = |id: u16| s.moves.iter().find(|m| m.0 == id);
        let paper_before: Vec<u8> = men.iter().filter_map(|m| m.paper).collect();
        for man in &mut men {
            let step = reach(man.id).filter(|_| man.scored.is_none());
            let clean = step.map_or(0, |m| m.2.saturating_sub(m.1));
            let real = man.at;
            if let Some(m) = step {
                man.at = m.2.max(m.1);
            }
            let Some(p) = man.paper.as_mut() else {
                continue;
            };
            if !open {
                continue;
            }
            let behind = *p < real || man.scored.is_some();
            let mut to = *p + clean;
            if behind {
                to = to.max(*p + hit);
                let pushed = s.walked && (1..*p).all(|b| paper_before.contains(&b));
                to = to.max(*p + pushed as u8);
            }
            *p = to.min(4);
        }
        // The batter.
        if let Some(r) = s.ruling {
            let step = reach(r.batter);
            if step.is_some() || s.runs.contains(&r.batter) {
                let to = if hit == 4 { 4 } else { step.map_or(1, |m| m.2) };
                men.push(Man {
                    scored: None,
                    id: r.batter,
                    at: to,
                    paper: (!gone && open).then_some(to),
                });
            }
            gone = false;
        }
        for &id in &s.runs {
            if let Some(k) = on(&men, id) {
                men[k].scored = Some((s.index, id));
            }
        }
        for m in &men {
            if let (Some(run), Some(4)) = (m.scored, m.paper) {
                earned.insert(run);
            }
        }
        // Where the men still on base really are.
        for m in &s.moves {
            if let Some(k) = on(&men, m.0) {
                men[k].at = men[k].at.max(s.reached(m.0));
            }
        }
    }
    earned
}

impl Step {
    fn read(
        index: usize,
        stint: usize,
        play: ev::PlayRecord<'_>,
        ruling: Option<PlayRuling>,
    ) -> Self {
        let errors = fielding_errors(play);
        let explained = play
            .events()
            .into_iter()
            .flat_map(|events| events.iter())
            .filter_map(|e| e.body_as_scorer_evidence())
            .any(|e| e.misplays().is_some());
        let mut step = Self {
            index,
            stint,
            errors,
            ruling,
            moves: Vec::new(),
            outs: Vec::new(),
            runs: Vec::new(),
            walked: ruling
                .is_some_and(|r| matches!(r.outcome, Outcome::Walk | Outcome::HitByPitch)),
            on_error: !explained
                && ruling.is_some_and(|r| {
                    matches!(
                        r.outcome,
                        Outcome::ReachedOnError | Outcome::ReachedOnThrowAward
                    )
                }),
            ends: BTreeMap::new(),
        };
        for e in play.events().into_iter().flat_map(|events| events.iter()) {
            if let Some(o) = e.body_as_runner_out() {
                step.outs.push(o.runner());
            } else if let Some(r) = e.body_as_run_scored() {
                step.runs.push(r.runner());
            } else if let Some(a) = e.body_as_runner_advanced() {
                // A step an error or a passed ball gave him (OBR 9.16), or that he took past where
                // he was going before a misplay.
                let given = matches!(a.cause(), AdvanceCause::Error | AdvanceCause::PassedBall);
                let held = step
                    .errors
                    .iter()
                    .flat_map(|x| &x.advanced)
                    .filter(|x| x.0 == a.runner())
                    .map(|x| x.1)
                    .min();
                let clean = if given { a.from_base() } else { a.to_base() };
                let clean = held.map_or(clean, |h| clean.min(h.max(a.from_base())));
                match step.moves.iter_mut().find(|m| m.0 == a.runner()) {
                    Some(m) if m.2 == a.from_base() => m.2 = clean,
                    Some(_) => {}
                    None => step.moves.push((a.runner(), a.from_base(), clean)),
                }
                step.ends.insert(a.runner(), a.to_base());
            }
        }
        step
    }

    /// The base he really had after the play.
    fn reached(&self, runner: u16) -> u8 {
        self.ends.get(&runner).copied().unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_schema::ev::ErrorKind;

    /// One plate appearance: the batter and what the scorer made of it, the men who moved
    /// (id, from, to), the outs and the runs.
    fn step(
        index: usize,
        batter: u16,
        outcome: Outcome,
        moves: &[(u16, u8, u8)],
        outs: &[u16],
        runs: &[u16],
    ) -> Step {
        Step {
            index,
            stint: 0,
            errors: Vec::new(),
            ruling: Some(PlayRuling {
                batter,
                outcome,
                choice_base: None,
                sacrifice_fly: false,
                sacrifice_bunt: false,
                rbi: 0,
                ground_double_play: false,
            }),
            moves: moves.to_vec(),
            outs: outs.to_vec(),
            runs: runs.to_vec(),
            walked: outcome == Outcome::Walk,
            on_error: false,
            ends: moves.iter().map(|m| (m.0, m.2)).collect(),
        }
    }

    fn error(lost_out: Option<(u16, u8)>, advanced: &[(u16, u8, u8)]) -> FieldingError {
        FieldingError {
            fielder: 0x186,
            kind: ErrorKind::Fielding,
            t: 1.0,
            lost_out,
            advanced: advanced.to_vec(),
        }
    }

    fn unearned(half: &[Step]) -> Vec<(usize, u16)> {
        let mut runs = Unearned::new();
        close(half, &mut runs);
        runs.into_iter().collect()
    }

    fn reached_on_error(index: usize, batter: u16) -> Step {
        let mut s = step(
            index,
            batter,
            Outcome::ReachedOnError,
            &[(batter, 0, 1)],
            &[],
            &[],
        );
        s.errors.push(error(Some((batter, 1)), &[]));
        s
    }

    fn home_run(index: usize, batter: u16, on: &[(u16, u8)]) -> Step {
        let mut moves: Vec<_> = on.iter().map(|&(id, base)| (id, base, 4)).collect();
        moves.push((batter, 0, 4));
        let runs: Vec<u16> = moves.iter().map(|m| m.0).collect();
        step(index, batter, Outcome::Hit(4), &moves, &[], &runs)
    }

    fn strikeout(index: usize, batter: u16) -> Step {
        step(index, batter, Outcome::Strikeout, &[], &[batter], &[])
    }

    #[test]
    fn a_half_without_errors_has_only_earned_runs() {
        let half = [
            step(0, 1, Outcome::Hit(1), &[(1, 0, 1)], &[], &[]),
            home_run(1, 2, &[(1, 1)]),
        ];
        assert!(unearned(&half).is_empty());
    }

    // 9.16(b)(3): the man who reached on the error is unearned; the home run behind him is the
    // batter's own.
    #[test]
    fn a_man_on_by_an_error_scores_an_unearned_run() {
        let half = [reached_on_error(0, 1), home_run(1, 2, &[(1, 1)])];
        assert_eq!(unearned(&half), [(1, 1)]);
    }

    // 9.16(a): after an error that should have been the third out nothing is earned.
    #[test]
    fn nothing_is_earned_after_the_third_out_on_paper() {
        let half = [
            strikeout(0, 1),
            strikeout(1, 2),
            reached_on_error(2, 3),
            home_run(3, 4, &[(3, 1)]),
            home_run(4, 5, &[]),
        ];
        assert_eq!(unearned(&half), [(3, 3), (3, 4), (4, 5)]);
    }

    // A man who should be out already makes a real out later: one out on paper, not two.
    #[test]
    fn a_man_out_on_paper_is_not_out_twice() {
        let mut force = step(1, 2, Outcome::Out, &[], &[1, 2], &[]);
        force.ruling.as_mut().unwrap().ground_double_play = true;
        let half = [reached_on_error(0, 1), force, home_run(2, 3, &[])];
        assert!(unearned(&half).is_empty(), "two out on paper: earned");
    }

    // The batter who is safe because the defense forced a man who should not be there would
    // have been out himself.
    #[test]
    fn a_choice_on_a_man_out_on_paper_is_the_batters_out() {
        let choice = step(1, 2, Outcome::FieldersChoice, &[(2, 0, 1)], &[1], &[]);
        let half = [reached_on_error(0, 1), choice, home_run(2, 3, &[(2, 1)])];
        assert_eq!(unearned(&half), [(2, 2)]);
    }

    // 9.16(d): second base on an error, home on a single. He scores from first only on more.
    #[test]
    fn an_extra_base_on_an_error_counts_when_a_later_hit_makes_up_for_it() {
        let first = || {
            let mut s = step(0, 1, Outcome::Hit(1), &[(1, 0, 1)], &[], &[]);
            s.errors.push(error(None, &[(1, 1, 2)]));
            s.ends.insert(1, 2);
            s
        };
        let scores = || step(1, 2, Outcome::Hit(1), &[(1, 2, 4), (2, 0, 1)], &[], &[1]);
        // On paper: first, and two bases with the single put him on third.
        assert_eq!(unearned(&[first(), scores()]), [(1, 1)]);
        // Another single brings him in there too.
        let again = step(2, 3, Outcome::Hit(1), &[(2, 1, 2), (3, 0, 1)], &[], &[]);
        assert!(unearned(&[first(), scores(), again]).is_empty());
        // A walk moves him only when the bases behind him are taken: first and third here.
        let walk = step(2, 3, Outcome::Walk, &[(2, 1, 2), (3, 0, 1)], &[], &[]);
        assert_eq!(unearned(&[first(), scores(), walk]), [(1, 1)]);
    }

    // 9.16(i): the reliever's own men are his, whatever outs were missed before him.
    #[test]
    fn a_reliever_gets_no_help_from_earlier_errors() {
        let mut half = vec![
            strikeout(0, 1),
            strikeout(1, 2),
            reached_on_error(2, 3),
            step(3, 4, Outcome::Walk, &[(3, 1, 2), (4, 0, 1)], &[], &[]),
            home_run(4, 5, &[(3, 2), (4, 1)]),
        ];
        assert_eq!(unearned(&half), [(4, 3), (4, 4), (4, 5)]);
        half[3].stint = 1;
        half[4].stint = 1;
        assert_eq!(
            unearned(&half),
            [(4, 3)],
            "only the starter's man is unearned"
        );
    }

    // 9.16(b)(1): a dropped foul fly, and then he hits.
    #[test]
    fn a_batter_who_was_given_another_chance_is_out_on_paper() {
        let mut dropped = strikeout(0, 1);
        dropped.ruling = None;
        dropped.outs.clear();
        dropped.errors.push(error(Some((1, 0)), &[]));
        let half = [
            dropped,
            home_run(1, 1, &[]),
            strikeout(2, 2),
            strikeout(3, 3),
        ];
        assert_eq!(unearned(&half), [(1, 1)]);
    }

    // The run of a fly for the third out on paper does not score there, though the real inning
    // goes on.
    #[test]
    fn a_fly_for_the_third_out_on_paper_brings_nobody_in() {
        let half = [
            step(0, 1, Outcome::Hit(3), &[(1, 0, 3)], &[], &[]),
            strikeout(1, 2),
            reached_on_error(2, 3),
            step(3, 4, Outcome::Out, &[(1, 3, 4)], &[4], &[1]),
        ];
        assert_eq!(unearned(&half), [(3, 1)]);
    }
}
