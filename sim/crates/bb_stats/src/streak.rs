//! Streaks: games in a row (stats-engine-spec §3.6).

use crate::line::{BatLine, PitLine};

/// What a game does to a streak.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Extends,
    Ends,
    /// The game leaves the streak as it was.
    Skips,
}

/// A hitting streak [S: OBR 9.23(b)]: it goes on through a game in which every plate appearance
/// was a walk, a hit batter or a sacrifice bunt. A sacrifice fly and no hit ends it.
pub fn hitting(b: &BatLine) -> Mark {
    match (b.h, b.ab + b.sf) {
        (0, 0) => Mark::Skips,
        (0, _) => Mark::Ends,
        _ => Mark::Extends,
    }
}

/// Games in a row on base by a hit, a walk or a hit batter.
pub fn on_base(b: &BatLine) -> Mark {
    match (b.h + b.bb + b.hbp, b.pa) {
        (_, 0) => Mark::Skips,
        (0, _) => Mark::Ends,
        _ => Mark::Extends,
    }
}

/// A pitcher's appearances in a row with no run charged to him, earned or not.
pub fn scoreless(p: &PitLine) -> Mark {
    if p.r > 0 { Mark::Ends } else { Mark::Extends }
}

/// A streak over a season's games in order. A later run must be longer to be the best.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Streak {
    /// The games of the run that is still going, and the day it began.
    pub now: u32,
    since: u16,
    /// The longest run: its games, and its first and last days.
    pub best: u32,
    pub from: u16,
    pub to: u16,
}

impl Streak {
    pub fn game(&mut self, day: u16, mark: Mark) {
        match mark {
            Mark::Skips => {}
            Mark::Ends => self.now = 0,
            Mark::Extends => {
                if self.now == 0 {
                    self.since = day;
                }
                self.now += 1;
                if self.now > self.best {
                    (self.best, self.from, self.to) = (self.now, self.since, day);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_walk_keeps_a_hitting_streak_and_a_sacrifice_fly_ends_it() {
        let hit = BatLine {
            pa: 4,
            ab: 4,
            h: 1,
            ..Default::default()
        };
        let walks = BatLine {
            pa: 3,
            bb: 3,
            ..Default::default()
        };
        let bunt = BatLine {
            pa: 1,
            sh: 1,
            ..Default::default()
        };
        let fly = BatLine {
            pa: 2,
            bb: 1,
            sf: 1,
            ..Default::default()
        };
        let run = BatLine {
            r: 1,
            g: 1,
            ..Default::default()
        };
        assert_eq!(
            [hit, walks, bunt, fly, run].map(|b| hitting(&b)),
            [
                Mark::Extends,
                Mark::Skips,
                Mark::Skips,
                Mark::Ends,
                Mark::Skips
            ]
        );
        assert_eq!(
            [hit, walks, bunt, fly, run].map(|b| on_base(&b)),
            [
                Mark::Extends,
                Mark::Extends,
                Mark::Ends,
                Mark::Extends,
                Mark::Skips
            ]
        );
        assert_eq!(
            [0, 1].map(|r| scoreless(&PitLine {
                r,
                ..Default::default()
            })),
            [Mark::Extends, Mark::Ends]
        );
    }

    #[test]
    fn the_first_of_two_equal_runs_is_the_best_and_the_last_one_is_going() {
        let mut s = Streak::default();
        for (day, mark) in [
            (1, Mark::Ends),
            (2, Mark::Extends),
            (3, Mark::Skips),
            (5, Mark::Extends),
            (6, Mark::Ends),
            (7, Mark::Extends),
            (9, Mark::Extends),
        ] {
            s.game(day, mark);
        }
        assert_eq!((s.now, s.best, s.from, s.to), (2, 2, 2, 5));
        s.game(10, Mark::Extends);
        assert_eq!((s.now, s.best, s.from, s.to), (3, 3, 7, 10));
        s.game(11, Mark::Ends);
        assert_eq!((s.now, s.best), (0, 3));
    }
}
