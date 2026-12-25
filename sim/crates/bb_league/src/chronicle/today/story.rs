//! Which of the things that happened on a day are news, and how big the news is.

use super::game::{Game, worth};
use super::{Season, Table, mix};
use crate::player::{PlayerId, TeamId};
use bb_stats::PitcherLine;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Kind {
    Champion,
    SeriesWon,
    Playoff,
    Perfect,
    NoHitter,
    /// A no-hitter by more than one pitcher.
    Together,
    FourHomers,
    ThreeHomers,
    Cycle,
    Strikeouts,
    Marathon,
    Comeback,
    Rout,
    WalkOff,
    Gem,
    BigBat,
    Duel,
    Slugfest,
    WinStreak,
    LoseStreak,
    Clinch,
    Opening,
    Trade,
    Arm,
    Bat,
    /// For the paper of the club that lost.
    Lost,
}

impl Kind {
    /// All of them, for the tests.
    #[cfg(test)]
    pub const ALL: [Kind; 26] = [
        Kind::Champion,
        Kind::SeriesWon,
        Kind::Playoff,
        Kind::Perfect,
        Kind::NoHitter,
        Kind::Together,
        Kind::FourHomers,
        Kind::ThreeHomers,
        Kind::Cycle,
        Kind::Strikeouts,
        Kind::Marathon,
        Kind::Comeback,
        Kind::Rout,
        Kind::WalkOff,
        Kind::Gem,
        Kind::BigBat,
        Kind::Duel,
        Kind::Slugfest,
        Kind::WinStreak,
        Kind::LoseStreak,
        Kind::Clinch,
        Kind::Opening,
        Kind::Trade,
        Kind::Arm,
        Kind::Bat,
        Kind::Lost,
    ];
}

/// One piece of news.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Story {
    pub kind: Kind,
    /// The biggest news goes on top.
    pub weight: i32,
    /// Its place in the day's games, or in the season's trades for a trade.
    pub at: usize,
    pub star: PlayerId,
    /// The star's club, and the other one.
    pub a: TeamId,
    pub b: TeamId,
    /// A number that the kind needs: the length of a streak.
    pub n: u32,
}

/// The news of one game by itself, the biggest first.
pub(super) fn of_game(g: &Game, at: usize) -> Vec<Story> {
    use Kind::*;
    let mut out = Vec::new();
    let clubs = g.clubs();
    let (w, l) = (g.winner, 1 - g.winner);
    let mut add = |kind: Kind, weight: i32, side: usize, star: PlayerId| {
        if star != 0 {
            let (a, b) = (clubs[side], clubs[1 - side]);
            out.push(Story {
                kind,
                weight,
                at,
                star,
                a,
                b,
                n: 0,
            });
        }
    };
    let n = |x: u32| x as i32;
    let (won, lost) = g.runs();
    let arms = &g.book.pitching[w];
    let outs: u32 = arms.iter().map(|p| p.outs).sum();
    if g.hits(l) == 0 && outs >= 27 {
        let reached = arms.iter().map(|p| p.bb + p.hbp).sum::<u32>() + g.book.teams[w].errors;
        let faced: u32 = arms.iter().map(|p| p.bf).sum();
        match &arms[..] {
            [one] if reached == 0 && faced == outs => add(Perfect, 950, w, one.player_id),
            [one] => add(NoHitter, 900, w, one.player_id),
            [first, ..] => add(Together, 850, w, first.player_id),
            [] => {}
        }
    }
    for (side, lines) in g.book.batting.iter().enumerate() {
        for b in lines {
            if b.hr >= 4 {
                add(FourHomers, 880, side, b.player_id);
            } else if b.hr == 3 {
                add(ThreeHomers, 460, side, b.player_id);
            }
            if b.singles > 0 && b.doubles > 0 && b.triples > 0 && b.hr > 0 {
                add(Cycle, 600, side, b.player_id);
            }
            if b.rbi >= 6 || b.h >= 5 {
                add(BigBat, 240 + 25 * n(b.rbi) + 15 * n(b.h), side, b.player_id);
            }
        }
    }
    for (side, lines) in g.book.pitching.iter().enumerate() {
        for p in lines.iter().filter(|p| p.k >= 13) {
            add(Strikeouts, 400 + 25 * (n(p.k) - 13), side, p.player_id);
        }
    }
    let bat = g.bat(w).map_or(0, |b| b.player_id);
    if let Some(p) = g.alone(w).filter(|p| p.r == 0 && p.k >= 2 && p.h > 0) {
        add(
            Gem,
            330 + 40 * (3 - n(p.h)).max(0) + 5 * n(p.k),
            w,
            p.player_id,
        );
    }
    if g.book.innings >= 14 {
        let hero = g.decider().map_or(bat, |(s, _)| s.by);
        add(Marathon, 360 + 15 * (n(g.book.innings) - 14), w, hero);
    }
    if g.deficit() >= 5 {
        add(Comeback, 330 + 25 * (n(g.deficit()) - 5), w, bat);
    }
    if won - lost >= 11 {
        add(Rout, 290 + 12 * (n(won - lost) - 11), w, bat);
    }
    if let Some(s) = g.walk_off() {
        let late = 10 * (n(g.book.innings) - 9);
        add(WalkOff, 220 + late + 30 * n(s.runs), w, s.by);
    }
    if lost >= 8 {
        add(Slugfest, 260 + 6 * n(won + lost - 16), w, bat);
    }
    let arm = g
        .starter(w)
        .filter(|p| p.outs >= 15 && p.k >= 2 && p.r <= 3);
    if let Some(p) = arm {
        let good = 6 * n(p.k) + 3 * n(p.outs) - 9 * n(p.h) - 14 * n(p.r) - 4 * n(p.bb);
        add(
            if won + lost <= 2 { Duel } else { Arm },
            80 + good,
            w,
            p.player_id,
        );
    }
    if let Some(b) = g.bat(w) {
        add(Bat, 70 + worth(b), w, b.player_id);
    }
    out.sort_by_key(|s| (std::cmp::Reverse(s.weight), s.kind));
    out
}

/// Everything worth telling about a day of a season, the biggest news first.
pub(super) fn of_day(season: &Season, day: u16, games: &[Game]) -> Vec<Story> {
    use Kind::*;
    let mut out: Vec<Story> = Vec::new();
    let (now, before) = (season.table(day), season.table(day - 1));
    let opening = season.first_day() == Some(day);
    for (at, g) in games.iter().enumerate() {
        let mut news = of_game(g, at);
        let Some(best) = news.first().copied() else {
            continue;
        };
        let (a, b) = (g.clubs()[g.winner], g.clubs()[1 - g.winner]);
        // The star of a story about the club is the best man of the winners.
        let hero = news.iter().find(|s| s.a == a).unwrap_or(&best).star;
        let sad = g.bat(1 - g.winner).map_or(0, |x| x.player_id);
        let mut add = |kind, weight, n| {
            news.push(Story {
                kind,
                weight,
                at,
                star: hero,
                a,
                b,
                n,
            });
        };
        if let Some((_, over)) = season.series_after(g.row.game_id) {
            add(Playoff, 500, 0);
            if over && season.champion_on(day) == Some(a) {
                add(Champion, 1000, 0);
            } else if over {
                add(SeriesWon, 750, 0);
            }
        } else {
            let run = now.run[a as usize];
            if run >= 7 {
                add(WinStreak, 300 + 14 * (run - 7), run as u32);
            }
            if clinched(season, &now, a) && !clinched(season, &before, a) {
                add(Clinch, 560, 0);
            }
            if opening {
                add(Opening, 480, 0);
            }
            let slide = -now.run[b as usize];
            if slide >= 7 {
                let weight = 290 + 14 * (slide - 7);
                let n = slide as u32;
                news.push(Story {
                    kind: LoseStreak,
                    weight,
                    at,
                    star: sad,
                    a: b,
                    b: a,
                    n,
                });
            }
        }
        news.push(Story {
            kind: Lost,
            weight: 0,
            at,
            star: sad,
            a: b,
            b: a,
            n: 0,
        });
        // Ordinary news takes its turn, so that one club does not have the front page every day.
        for s in &mut news {
            if matches!(s.kind, Arm | Bat | WalkOff | Duel) {
                s.weight += (mix(&[season.number as u64, day as u64, s.star as u64]) % 60) as i32;
            }
        }
        out.extend(news);
    }
    let traded = season.trades.iter().enumerate();
    // A trade is made after the games of its day, or before the season: the next paper has it.
    let last = season.rows.iter().map(|r| r.day).rfind(|d| *d < day);
    // A trade for draft picks alone has no man for the paper to write about on one side.
    for (at, t) in traded.filter(|(_, t)| t.day < day && last.is_none_or(|d| d <= t.day)) {
        let Some(&star) = t
            .offer
            .a_gives
            .first()
            .filter(|_| !t.offer.b_gives.is_empty())
        else {
            continue;
        };
        let men = t.offer.a_gives.len() + t.offer.b_gives.len();
        let weight = 230 + 25 * men as i32;
        out.push(Story {
            kind: Trade,
            weight,
            at,
            star,
            a: t.offer.a,
            b: t.offer.b,
            n: 0,
        });
    }
    out.retain(|s| s.star != 0);
    out.sort_by_key(|s| (std::cmp::Reverse(s.weight), s.at, s.kind));
    out
}

/// Nobody in its division can still reach the club.
fn clinched(season: &Season, t: &Table, club: TeamId) -> bool {
    let me = &season.teams[club as usize];
    let mut rivals = season
        .teams
        .iter()
        .filter(|o| o.id != club && (o.league, o.division) == (me.league, me.division))
        .peekable();
    rivals.peek().is_some()
        && rivals.all(|o| {
            let o = o.id as usize;
            let left = u32::from(season.games_each).saturating_sub(t.won[o] + t.lost[o]);
            t.won[club as usize] > t.won[o] + left
        })
}

/// "seven", "six and two-thirds": innings in words come from the outs.
pub(super) fn innings(p: &PitcherLine) -> String {
    use super::super::tell::number;
    let whole = (p.outs / 3) as i32;
    match (whole, p.outs % 3) {
        (1, 0) => "one inning".into(),
        (n, 0) => format!("{} innings", number(n)),
        (0, 1) => "a third of an inning".into(),
        (0, _) => "two-thirds of an inning".into(),
        (n, 1) => format!("{} and a third innings", number(n)),
        (n, _) => format!("{} and two-thirds innings", number(n)),
    }
}
