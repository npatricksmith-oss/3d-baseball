//! One played game as a reporter sees it: the box score, how each run came in, and what was
//! special about it.

use crate::player::PlayerId;
use crate::statstore::GameRow;
use bb_schema::ev::{self, EventBody, HitKind};
use bb_schema::log::{self, LogError};
use bb_stats::scorer::{Outcome, ScorerOptions, score_play_with_options};
use bb_stats::{BatterLine, BoxScore, PitcherLine, box_score};
use std::collections::BTreeMap;

/// How a run came in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// A hit of this many bases.
    Hit(u8),
    Walk,
    HitByPitch,
    Fly,
    /// A ball in play that was no hit: an out, a fielder's choice or an error.
    InPlay,
    /// Without the batter: a steal of home or a throw that got away.
    Alone,
}

/// A play that brought in at least one run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Score {
    pub inning: u8,
    /// 0 the visitors, 1 the home side.
    pub side: usize,
    /// The batter, or the runner when the batter had no part in it.
    pub by: PlayerId,
    pub how: How,
    pub runs: u32,
    /// The runs of both sides after the play.
    pub after: [u32; 2],
    /// The speed of the ball off the bat, miles an hour, on a home run.
    pub mph: Option<u32>,
}

#[derive(Clone, Debug)]
pub(super) struct Game {
    pub row: GameRow,
    pub book: BoxScore,
    pub scores: Vec<Score>,
    /// 0 the visitors, 1 the home side.
    pub winner: usize,
}

impl Game {
    pub fn read(row: GameRow, bytes: &[u8]) -> Result<Game, LogError> {
        Ok(Game {
            book: box_score(bytes)?,
            scores: scores(bytes)?,
            winner: usize::from(row.runs[1] > row.runs[0]),
            row,
        })
    }

    pub fn clubs(&self) -> [u16; 2] {
        [self.row.away, self.row.home]
    }

    /// Runs of the winner, then of the loser.
    pub fn runs(&self) -> (u32, u32) {
        let r = self.row.runs.map(u32::from);
        (r[self.winner], r[1 - self.winner])
    }

    /// The most runs that the winner was behind.
    pub fn deficit(&self) -> u32 {
        let behind = |s: &Score| s.after[1 - self.winner].saturating_sub(s.after[self.winner]);
        self.scores.iter().map(behind).max().unwrap_or(0)
    }

    /// The play that gave the winner the lead for good, and the score before it.
    pub fn decider(&self) -> Option<(&Score, [u32; 2])> {
        let ahead = |after: [u32; 2]| after[self.winner] > after[1 - self.winner];
        let last = self.scores.iter().rposition(|s| !ahead(s.after));
        let at = last.map_or(0, |i| i + 1);
        let before = last.map_or([0, 0], |i| self.scores[i].after);
        self.scores.get(at).map(|s| (s, before))
    }

    /// The home side won it with the last play.
    pub fn walk_off(&self) -> Option<&Score> {
        let (last, _) = self.decider().filter(|(s, _)| s.side == 1)?;
        (last.after.map(|r| r as u16) == self.row.runs
            && u32::from(last.inning) == self.book.innings
            && last.inning >= 9)
            .then_some(last)
    }

    /// The line of the man who pitched the whole game for a side.
    pub fn alone(&self, side: usize) -> Option<&PitcherLine> {
        match &self.book.pitching[side][..] {
            [one] => Some(one),
            _ => None,
        }
    }

    /// Is the man one of the pitchers of the game?
    pub fn pitched(&self, id: PlayerId) -> bool {
        let mut arms = self.book.pitching.iter().flatten();
        arms.any(|p| p.player_id == id && p.outs > 0)
    }

    pub fn hits(&self, side: usize) -> u32 {
        self.book.teams[side].h
    }

    pub fn starter(&self, side: usize) -> Option<&PitcherLine> {
        self.book.pitching[side].iter().find(|p| p.starter)
    }

    pub fn decision(&self, side: usize, kind: char) -> Option<&PitcherLine> {
        self.book.pitching[side].iter().find(|p| p.decision == kind)
    }

    /// The best hitter of a side in this game.
    pub fn bat(&self, side: usize) -> Option<&BatterLine> {
        let lines = self.book.batting[side].iter();
        lines.max_by_key(|b| (worth(b), std::cmp::Reverse(b.batting_order)))
    }
}

/// How good a day with the bat was, in points that mean something only against each other.
pub(super) fn worth(b: &BatterLine) -> i32 {
    let n = |x: u32| x as i32;
    10 * n(b.h)
        + 8 * n(b.doubles)
        + 16 * n(b.triples)
        + 26 * n(b.hr)
        + 11 * n(b.rbi)
        + 5 * n(b.runs)
        + 5 * n(b.bb)
        - 4 * n(b.ab - b.h.min(b.ab))
}

/// Every play of a log that brought in a run, in order.
fn scores(bytes: &[u8]) -> Result<Vec<Score>, LogError> {
    let read = log::read(bytes)?;
    // Who is behind each number of the log now; a substitute takes the number of his place.
    let mut who: BTreeMap<u16, PlayerId> = BTreeMap::new();
    if let Some(config) = read.header.config() {
        for team in [config.away(), config.home()].into_iter().flatten() {
            for man in team.roster().into_iter().flatten() {
                if man.agent_id() != 0 && man.batting_order() > 0 {
                    who.insert(man.agent_id(), man.player_id());
                }
            }
        }
    }
    let mut out = Vec::new();
    let (mut side, mut inning, mut outs, mut after) = (0, 1, 0, [0u32; 2]);
    for play in &read.plays {
        let Some(events) = play.events() else {
            continue;
        };
        let ruling = score_play_with_options(*play, outs, ScorerOptions::default());
        let (mut runs, mut runner, mut batter, mut mph) = (0, None, None, None);
        // The play that ends a half can also hold the start of the next one, after its runs.
        let mut half = (inning, side);
        for e in events.iter() {
            match e.body_type() {
                EventBody::HalfInningStarted => {
                    let new = e.body_as_half_inning_started().unwrap();
                    side = usize::from(new.half() != ev::HalfInning::Top);
                    (inning, outs) = (new.inning(), 0);
                }
                EventBody::Substitution => {
                    let s = e.body_as_substitution().unwrap();
                    if s.batting_slot() > 0 {
                        let team = (s.in_agent() >> 8) & 1;
                        who.insert((team << 8) | s.batting_slot() as u16, s.in_player());
                    }
                }
                EventBody::BattedBall => {
                    let v = e.body_as_batted_ball().unwrap().exit_velocity_mps();
                    mph = Some((v / 0.44704).round() as u32);
                }
                EventBody::RunnerOut => outs += 1,
                EventBody::RunScored => {
                    runs += 1;
                    half = (inning, side);
                    let r = e.body_as_run_scored().unwrap().runner();
                    runner = who.get(&r).copied().or(runner);
                }
                EventBody::PlateAppearanceEnded => {
                    let pa = e.body_as_plate_appearance_ended().unwrap();
                    batter = who.get(&pa.batter()).copied();
                }
                _ => {}
            }
        }
        if runs == 0 {
            continue;
        }
        let (inning, side) = half;
        after[side] += runs;
        let how = ruling.map_or(How::Alone, |r| match r.outcome {
            Outcome::Hit(bases) => How::Hit(bases),
            Outcome::Walk => How::Walk,
            Outcome::HitByPitch => How::HitByPitch,
            Outcome::Strikeout => How::Alone,
            _ if r.sacrifice_fly => How::Fly,
            _ => How::InPlay,
        });
        let by = if how == How::Alone { runner } else { batter };
        out.push(Score {
            inning,
            side,
            by: by.or(runner).unwrap_or(0),
            how,
            runs,
            after,
            mph: mph.filter(|_| how == How::Hit(HitKind::HomeRun.0)),
        });
    }
    Ok(out)
}
