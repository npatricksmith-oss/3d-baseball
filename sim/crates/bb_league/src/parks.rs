//! What each club's park does to scoring, and the league's constants as they read in it
//! (stats-engine-spec §4.1).
//!
//! A park factor is measured from the games alone: the runs of both sides in a club's home
//! games against its road games. The same two clubs' hitters and pitchers are in both, so what
//! is left over is the park. The method is FanGraphs' [S: "Park Factors - 5 Year Regressed",
//! library.fangraphs.com/park-factors-5-year-regressed]:
//!
//! 1. *Raw:* `H x T / ((T - 1) x R + H)`, H and R the scoring at home and on the road, T the
//!    clubs. An average park is one of the T parks, and not the mean of the other ones.
//! 2. *Half:* `(raw + 1) / 2`. A player plays half his games at home.
//! 3. *Pulled toward 1* by the size of the sample, with up to five seasons counted. FanGraphs
//!    goes by 0.6 of one season's number, 0.7 of two's, 0.8 of three's and 0.9 of four's or
//!    five's. Here it is `n / (n + 2/3)` for n seasons of 162 games: 0.60, 0.75, 0.82, 0.86 and
//!    0.88, which also has an answer for the third week of April [E].
//!
//! Two differences. Scoring is counted for each out and not for each game, because the home
//! side does not bat in the ninth when it leads (Baseball-Reference corrects for that too). And
//! the factors are set so that the league's average, by innings, is exactly 1: what one club's
//! men gain, the others lose.

use crate::player::{PlayerId, TeamId};
use crate::season::League;
use crate::statbook::{Book, Level, SPLIT_AWAY, SPLIT_HOME, Split};
use bb_stats::game::GameBook;
use bb_stats::line::{read_varint, write_varint};
use bb_stats::rates::{self, Constants};
use std::collections::BTreeMap;

/// Seasons a park factor is measured over: the season itself and the ones before it.
pub const SEASONS: i32 = 5;
/// A factor counts its sample against this many 162-game seasons of an average park [E], so
/// that one season counts 0.6 [S: FanGraphs].
pub const REGRESS_SEASONS: f64 = 2.0 / 3.0;

/// Both sides' totals in some games of a club.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Scoring {
    pub games: u32,
    pub runs: u32,
    pub homers: u32,
    pub outs: u32,
}

impl Scoring {
    fn of(g: &GameBook) -> Scoring {
        let mut s = Scoring {
            games: 1,
            ..Default::default()
        };
        for side in &g.sides {
            let pit = side.pitching_total();
            s.runs += side.runs;
            s.homers += pit.hr;
            s.outs += pit.outs;
        }
        s
    }

    fn each(&mut self, o: &Scoring, f: fn(u32, u32) -> u32) {
        self.games = f(self.games, o.games);
        self.runs = f(self.runs, o.runs);
        self.homers = f(self.homers, o.homers);
        self.outs = f(self.outs, o.outs);
    }
}

/// A club's games in its own park and in the others'.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Grounds {
    pub home: Scoring,
    pub road: Scoring,
}

/// Each club's grounds in one book.
pub type AllGrounds = BTreeMap<TeamId, Grounds>;

/// Put one game in (`teams`: away, home), or take it out again.
pub(crate) fn count(all: &mut AllGrounds, g: &GameBook, teams: [TeamId; 2], put: bool) {
    let game = Scoring::of(g);
    let step = if put { |a, b| a + b } else { |a, b| a - b };
    all.entry(teams[0]).or_default().road.each(&game, step);
    all.entry(teams[1]).or_default().home.each(&game, step);
    all.retain(|_, g| *g != Grounds::default());
}

/// Put another book's games in.
pub fn add(all: &mut AllGrounds, more: &AllGrounds) {
    for (team, g) in more {
        let sum = all.entry(*team).or_default();
        sum.home.each(&g.home, |a, b| a + b);
        sum.road.each(&g.road, |a, b| a + b);
    }
}

/// The grounds as stored after a season's run environment: nothing at all for a season from
/// before they were counted.
pub(crate) fn write(all: &AllGrounds, out: &mut Vec<u8>) {
    if all.is_empty() {
        return;
    }
    write_varint(out, all.len() as u64);
    for (team, g) in all {
        write_varint(out, u64::from(*team));
        for s in [g.home, g.road] {
            for n in [s.games, s.runs, s.homers, s.outs] {
                write_varint(out, u64::from(n));
            }
        }
    }
}

pub(crate) fn read(b: &mut &[u8]) -> Option<AllGrounds> {
    let mut all = AllGrounds::new();
    if b.is_empty() {
        return Some(all);
    }
    for _ in 0..read_varint(b)? {
        let team = TeamId::try_from(read_varint(b)?).ok()?;
        let mut number = || u32::try_from(read_varint(b)?).ok();
        let mut scoring = || {
            Some(Scoring {
                games: number()?,
                runs: number()?,
                homers: number()?,
                outs: number()?,
            })
        };
        let (home, road) = (scoring()?, scoring()?);
        all.insert(team, Grounds { home, road });
    }
    Some(all)
}

/// One club's park, against the average park of its league.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Park {
    /// The games it was measured from: at home and on the road, over all its seasons.
    pub games: u32,
    /// Scoring at home against an average park, as played: no allowance for luck.
    pub raw_runs: f64,
    pub raw_homers: f64,
    /// The best estimate of the same, pulled toward 1 by the size of the sample.
    pub runs: f64,
    pub homers: f64,
}

impl Park {
    fn of(g: &Grounds, clubs: f64) -> Park {
        let raw = |home: u32, road: u32| {
            let rate = |n: u32, outs: u32| {
                if outs > 0 {
                    f64::from(n) / f64::from(outs)
                } else {
                    0.0
                }
            };
            let (h, r) = (rate(home, g.home.outs), rate(road, g.road.outs));
            // Nothing scored, or not a game of both kinds: nothing is known.
            if h + r <= 0.0 || g.home.outs == 0 || g.road.outs == 0 {
                return 1.0;
            }
            h * clubs / ((clubs - 1.0) * r + h)
        };
        let games = g.home.games + g.road.games;
        let seasons = f64::from(games) / 162.0;
        let weight = seasons / (seasons + REGRESS_SEASONS);
        let (raw_runs, raw_homers) = (
            raw(g.home.runs, g.road.runs),
            raw(g.home.homers, g.road.homers),
        );
        Park {
            games,
            raw_runs,
            raw_homers,
            runs: 1.0 + weight * (raw_runs - 1.0),
            homers: 1.0 + weight * (raw_homers - 1.0),
        }
    }
}

/// The parks of `books`' clubs, from all those seasons together.
fn parks<'a>(books: impl Iterator<Item = &'a Book>) -> BTreeMap<TeamId, Park> {
    let mut all = AllGrounds::new();
    books.for_each(|book| add(&mut all, &book.grounds));
    let clubs = all.len() as f64;
    all.iter().map(|(t, g)| (*t, Park::of(g, clubs))).collect()
}

/// A season's constants, and what each club's men gain from the parks they play in. A player's
/// numbers are read against the constants of [`Yardstick::player`], a club's against
/// [`Yardstick::club`]'s, and the league's own against `league`.
#[derive(Clone, Debug, PartialEq)]
pub struct Yardstick {
    /// The league's constants, in an average park.
    pub league: Constants,
    pub parks: BTreeMap<TeamId, Park>,
    /// The scoring in all of a club's games against the league's: half its park's, set so that
    /// the league's average is 1.
    factor: BTreeMap<TeamId, f64>,
}

impl Yardstick {
    /// `book`'s constants with these parks. No parks: every club plays in an average one.
    pub fn new(book: &Book, parks: BTreeMap<TeamId, Park>) -> Yardstick {
        let mut factor: BTreeMap<TeamId, f64> = parks
            .iter()
            .map(|(t, p)| (*t, (p.runs + 1.0) / 2.0))
            .collect();
        // By the innings the club's pitchers threw: then the runs its pitchers are expected to
        // allow add up to the league's.
        let (mut outs, mut weighed) = (0.0, 0.0);
        for ((_, team), line) in &book.pit {
            outs += f64::from(line.outs);
            weighed += f64::from(line.outs) * factor.get(team).copied().unwrap_or(1.0);
        }
        if weighed > 0.0 {
            factor.values_mut().for_each(|f| *f *= outs / weighed);
        }
        let mut yard = Yardstick {
            league: book.constants(),
            parks,
            factor,
        };
        // What the parks take off the hitters' runs does not quite add up to zero: the league
        // adjustment has the rest, as it has their positions'.
        let c = &yard.league;
        let taken = |((_, team), line): (&(PlayerId, TeamId), &bb_stats::line::BatLine)| {
            rates::park_wraa(line, &yard.club(*team)) - rates::wraa(line, c)
        };
        let taken: f64 = book.bat.iter().map(taken).sum();
        yard.league.league_adj_pa += rates::league_adjustment(taken, yard.league.bat.pa);
        yard
    }

    fn at(&self, park: f64) -> Constants {
        Constants {
            park,
            ..self.league.clone()
        }
    }

    /// The constants as a club's men see them over a season.
    pub fn club(&self, team: TeamId) -> Constants {
        self.at(self.factor.get(&team).copied().unwrap_or(1.0))
    }

    /// The constants in one game, by the club whose park it was in: all of that park.
    pub fn game(&self, home: TeamId) -> Constants {
        self.at(2.0 * self.club(home).park - 1.0)
    }

    /// The constants as a player sees them: his clubs', by how much he played for each.
    pub fn player(&self, book: &Book, id: PlayerId) -> Constants {
        self.at(self.player_factor(book, id))
    }

    fn player_factor(&self, book: &Book, id: PlayerId) -> f64 {
        let (mut played, mut weighed) = (0.0, 0.0);
        for team in book.clubs_of(id) {
            let bat = book.bat.get(&(id, team)).map_or(0, |b| b.pa);
            let pit = book.pit.get(&(id, team)).map_or(0, |p| p.bf);
            let n = f64::from(bat + pit);
            played += n;
            weighed += n * self.factor.get(&team).copied().unwrap_or(1.0);
        }
        if played > 0.0 { weighed / played } else { 1.0 }
    }

    /// The constants for a player's games at home or away alone: the whole of his park, or an
    /// average one. Any other split is his season's.
    pub fn split(&self, book: &Book, id: PlayerId, split: Split) -> Constants {
        let whole = self.player_factor(book, id);
        self.at(match split {
            SPLIT_HOME => 2.0 * whole - 1.0,
            SPLIT_AWAY => 1.0,
            _ => whole,
        })
    }
}

impl League {
    /// A season's constants with its clubs' parks, measured over that season and up to four
    /// before it. The playoffs are too few games to measure a park: they use the regular
    /// season's.
    pub fn yardstick(&self, season: i32, level: Level) -> Option<Yardstick> {
        let book = self.stat_book(season, level)?;
        let measured = if level == Level::Post {
            Level::Big
        } else {
            level
        };
        let seasons = (0..SEASONS).filter_map(|k| self.stat_book(season - k, measured));
        Some(Yardstick::new(book, parks(seasons)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scout::FogConfig;
    use bb_stats::line::{BatLine, PitLine};

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    fn scoring(games: u32, runs: u32, outs: u32) -> Scoring {
        Scoring {
            games,
            runs,
            homers: runs / 4,
            outs,
        }
    }

    /// The published formula by hand: a park with a fifth more scoring, in a league of 30.
    #[test]
    fn a_park_factor_is_the_published_one_by_hand() {
        let g = Grounds {
            home: scoring(81, 840, 4200),
            road: scoring(81, 700, 4200),
        };
        let p = Park::of(&g, 30.0);
        // Raw = 1.2 x 30 / (29 + 1.2); one season counts 0.6.
        assert!(close(p.raw_runs, 36.0 / 30.2));
        assert!(close(p.runs, 1.0 + 0.6 * (36.0 / 30.2 - 1.0)));
        assert_eq!((p.games, p.raw_homers > 1.19), (162, true));
        // Fewer outs at home for the same runs is more scoring, not the same.
        let short = Grounds {
            home: scoring(81, 840, 4000),
            ..g
        };
        assert!(Park::of(&short, 30.0).raw_runs > p.raw_runs);
        // More seasons count for more, and a week for next to nothing.
        let weight = |games: u32| {
            let g = Grounds {
                home: scoring(games, 12 * games, 54 * games),
                road: scoring(games, 10 * games, 54 * games),
            };
            let p = Park::of(&g, 30.0);
            (p.runs - 1.0) / (p.raw_runs - 1.0)
        };
        assert!(close(weight(81), 0.6) && close(weight(405), 5.0 / (5.0 + 2.0 / 3.0)));
        assert!(weight(3) < 0.06);
        // Nothing scored, or no road game yet: an average park.
        assert_eq!(Park::of(&Grounds::default(), 30.0).runs, 1.0);
        let home_only = Grounds {
            home: scoring(3, 30, 160),
            ..Default::default()
        };
        assert_eq!(Park::of(&home_only, 30.0).runs, 1.0);
    }

    /// Two clubs with the same line in two different parks: the one in the hitters' park is
    /// worth less, and the pitchers the other way round. The league's sums do not move.
    #[test]
    fn the_same_line_is_worth_less_in_a_hitters_park() {
        let mut book = Book::default();
        let bat = BatLine {
            g: 150,
            pa: 6000,
            ab: 5400,
            h: 1400,
            d2: 280,
            hr: 180,
            bb: 600,
            r: 700,
            ..Default::default()
        };
        let pit = PitLine {
            g: 162,
            outs: 4374,
            bf: 6000,
            ab: 5400,
            h: 1400,
            d2: 280,
            hr: 180,
            bb: 600,
            r: 700,
            er: 700,
            ..Default::default()
        };
        for team in 0..4 {
            book.bat.insert((u32::from(team), team), bat);
            book.pit.insert((10 + u32::from(team), team), pit);
            let runs = [900, 700, 700, 500][usize::from(team)];
            let home = scoring(81, runs, 4300);
            book.grounds.insert(
                team,
                Grounds {
                    home,
                    road: scoring(81, 700, 4300),
                },
            );
        }
        let yard = Yardstick::new(&book, parks([&book].into_iter()));
        let seen = |id| yard.player(&book, id);
        assert!(seen(0).park > 1.05 && seen(3).park < 0.95);
        let worth = |id| rates::batter_war(&book.player_bat(id), &[], &seen(id)).war;
        assert!(worth(0) < worth(1) - 0.5 && worth(1) < worth(3) - 0.5);
        let kept = |id| rates::pitcher_war(&book.player_pit(id), &seen(id));
        assert!(kept(10) > kept(11) + 0.5 && kept(11) > kept(13) + 0.5);
        let plus = |id| rates::ops_plus(&book.player_bat(id), &seen(id));
        assert!(plus(0) < 100.0 && plus(3) > 100.0);
        assert!(rates::era_plus(&pit, &seen(10)) > rates::era_plus(&pit, &seen(13)));
        // The whole league is still worth its replacement level.
        let c = &yard.league;
        let hitters: f64 = (0..4).map(worth).sum();
        let neutral = Yardstick::new(&book, BTreeMap::new());
        let before: f64 = (0..4)
            .map(|id| rates::batter_war(&book.player_bat(id), &[], &neutral.player(&book, id)).war)
            .sum();
        assert!((hitters - before).abs() < 1e-6, "{hitters} {before}");
        let pitchers: f64 = (10..14).map(kept).sum();
        assert!((pitchers - c.repl_out * f64::from(c.pit.outs) / c.rpw).abs() < 1e-6);
        // His home games are in the whole park, and his road games in average ones.
        let at_home = yard.split(&book, 0, SPLIT_HOME).park;
        assert!(close(at_home - 1.0, 2.0 * (seen(0).park - 1.0)));
        assert_eq!(yard.split(&book, 0, SPLIT_AWAY).park, 1.0);
        assert_eq!(yard.game(0).park, at_home);
        // Traded in the middle of the season: half of each club's park.
        book.bat.insert((99, 0), bat);
        book.bat.insert((99, 3), bat);
        let half = (yard.club(0).park + yard.club(3).park) / 2.0;
        assert!(close(yard.player(&book, 99).park, half));
    }

    /// A played season: each game is one club's home game and the other's road game, the counts
    /// are the box scores', and a stored book reads back the same.
    #[test]
    fn every_game_counts_once_at_home_and_once_on_the_road() {
        let mut l = League::with_fog(6, 4, 6, FogConfig::default()).unwrap();
        while l.play_day(4).unwrap() {}
        for level in [Level::Big, Level::Farm] {
            let book = l.stat_book(l.season, level).unwrap();
            let sum = |side: fn(&Grounds) -> Scoring| {
                let mut all = Scoring::default();
                let add = |a, b| a + b;
                book.grounds.values().for_each(|g| all.each(&side(g), add));
                all
            };
            let (bat, pit, _) = book.totals();
            let want = Scoring {
                games: book.games,
                runs: bat.r,
                homers: bat.hr,
                outs: pit.outs,
            };
            assert_eq!((sum(|g| g.home), sum(|g| g.road)), (want, want));
            let mut back = Book::default();
            back.take_env_row(book.games, &book.env_row()).unwrap();
            assert_eq!((&back.grounds, &back.env), (&book.grounds, &book.env));
            // A season from before the parks were counted has none, and reads as neutral.
            let old = Book {
                grounds: AllGrounds::new(),
                ..book.clone()
            };
            let mut back = Book::default();
            back.take_env_row(old.games, &old.env_row()).unwrap();
            assert!(back.grounds.is_empty());
            assert_eq!(
                Yardstick::new(&old, parks([&old].into_iter())).club(0).park,
                1.0
            );
        }
        // The playoffs are read in the regular season's parks.
        let (big, post) = (
            l.yardstick(l.season, Level::Big),
            l.yardstick(l.season, Level::Post),
        );
        assert_eq!(big.unwrap().parks, post.unwrap().parks);
        assert!(l.yardstick(l.season + 1, Level::Big).is_none());
    }
}
