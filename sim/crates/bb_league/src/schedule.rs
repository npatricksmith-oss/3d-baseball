//! The season schedule: its generator and its validator (league-spec §2.2; L2, L3).
//!
//! **The validator is the specification** ([`validate_full`]): a schedule is good when the
//! validator passes it, however it was made. The generator is one way to make a good one.
//!
//! # How the full-size generator builds 162 games
//!
//! The season is 52 **rounds**. In a round every club plays one series. A league has 15
//! clubs, an odd number, so every round has an odd number of interleague series.
//!
//! Clubs are put in *slots*: league (0 or 1), block (0 to 2) and place (0 to 4). A block is a
//! division of one league and the division of the other league that holds its rivals; a club
//! and its rival have the same block and place. (The rivals of a division must therefore all
//! be in one division of the other league: [`ScheduleError::RivalsCrossDivisions`].)
//!
//! | Rounds | In each league | Interleague series |
//! | :--- | :--- | :--- |
//! | 20 division rounds | each division: two series, one club left over | 3: the left-over clubs, block against block |
//! | 30 league rounds | two divisions play each other, club against club; one division is free | 5: the two free divisions, club against club |
//! | 2 rival rounds | nothing | 15: every club against its rival, two games |
//!
//! - *Division rounds.* A club is left over four times, once against each club of the rival
//!   division except its rival (round `(c, a)`, `c` 1 to 4, `a` 0 to 4: place `a` of one league
//!   and place `a + c` of the other are left over). With place `t` left over, the other four
//!   pair in one of three ways; the way `{t+1, t−1}, {t+2, t−2}` is used at `c` 1 and 2, the
//!   other two once each. Every pair of a division then meets four times.
//! - *League rounds.* Round `(D, E, q)`: block `D` of league 0 and block `E ≠ D` of league 1
//!   are free and play each other, place `i` against place `i + q`. In each league the other
//!   two blocks play, place `i` against place `i + q`. Every pair of different divisions of a
//!   league then meets twice, and every interleague pair of different blocks once.
//! - *Four-game series.* A division pair's four-game series is its round at `c` = 1: those
//!   five rounds are four days long. A pair of different divisions has seven games when its
//!   places differ by `s` or `s + 1` (`s` = the season number mod 5, so the seven-game clubs
//!   rotate); its four-game series is in one of six four-day league rounds. In a four-day round
//!   a three-game series has an off day at the end.
//! - *Home and away* come from fixed orientations of each opponent graph, and everything is
//!   reversed in odd seasons, but the two series of a seven-game pair (below).
//! - *Two sets of slots* (owner ruling of 2026-12-14: a club does not keep one slot of the
//!   plan for the life of the league, because the opponent pattern then repeats every five
//!   seasons). The **venue slots** (`league_slots`) are drawn once and never again; they give
//!   only the orientations: which club of an interleague pair hosts, and which club of a
//!   division pair hosts its four-game series. These reverse each season, so they are rules
//!   of the real clubs for the life of the league. The **plan slots** (`cycle_plan`) say who
//!   meets whom in which round, and so who has seven games with whom. They are drawn again
//!   for each *cycle* of five seasons, with the order in which the cycle uses `s` = 0 to 4.
//!   In a cycle a pair of different divisions has seven games in exactly two seasons, with
//!   the four-game series once at each park; the next cycle draws other seven-game clubs,
//!   so the pattern of a cycle does not come back.
//! - *Order and days.* The order of the 52 rounds is drawn from the `ScheduleBuild` stream so
//!   that no two clubs meet in rounds next to each other and no club has more than
//!   [`MAX_SAME_VENUE`] series in a row at home or away. Twenty league-wide off days go between
//!   rounds, evenly. 5 × 4 + 6 × 4 + 39 × 3 + 2 × 2 = 165 days of play and 20 off days: 185
//!   days, and 23 off days a club. An order that cannot be finished is thrown away and the next
//!   attempt is drawn; the first schedule the validator passes wins.
//!
//! # Small leagues
//!
//! A test league of any even size plays a round robin of three-game series
//! ([`small_season`]; league-spec §2.1 item 1), checked by [`validate_small`].

use crate::player::TeamId;
use crate::stream::{Seeds, index, rng, shuffle};
use crate::teams::Team;
use bb_math::Purpose;

/// At most this many series in a row at home, or away [C].
pub const MAX_SAME_VENUE: u32 = 4;
/// At most this many days in a row with a game [E] (league-spec §2.2).
pub const MAX_DAYS_IN_A_ROW: u32 = 13;
/// A club's off days in a full season [E] (league-spec §2.2).
pub const OFF_DAYS: (u32, u32) = (22, 24);
/// League-wide off days between rounds in a full season.
pub const LEAGUE_OFF_DAYS: usize = 20;
/// The generator gives up after this many attempts.
pub const MAX_ATTEMPTS: u32 = 20_000;

/// Game ids (league-spec §4.5): `season × 100,000 + n`. A regular-season game of the big
/// league has `n` from 1 in schedule order; a playoff game 10,000 to 10,999; a farm game
/// 50,000 to 59,999. One id names one game of one season at one level.
pub const GAME_ID_SEASON: u32 = 100_000;
pub const REGULAR_N_MAX: u32 = 9_999;
pub const PLAYOFF_N: u32 = 10_000;
pub const FARM_N: u32 = 50_000;
pub const FARM_N_MAX: u32 = 59_999;
/// A practice game's number. It is never in a schedule or a save.
pub const PRACTICE_N: u32 = 60_000;

/// The id of game `n` of `season`.
pub fn game_id(season: i32, n: u32) -> u32 {
    season as u32 * GAME_ID_SEASON + n
}

/// A game's number inside its season.
pub fn game_n(game_id: u32) -> u32 {
    game_id % GAME_ID_SEASON
}

/// The season a game id names.
pub fn game_season(game_id: u32) -> i32 {
    (game_id / GAME_ID_SEASON) as i32
}

/// Is this the id of a farm game?
pub fn is_farm(game_id: u32) -> bool {
    (FARM_N..=FARM_N_MAX).contains(&game_n(game_id))
}

/// Is this the id of a playoff game?
pub fn is_playoff(game_id: u32) -> bool {
    (PLAYOFF_N..FARM_N).contains(&game_n(game_id))
}

/// One series: `games` games on consecutive days from `first_day`, all at `home`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Series {
    pub round: u16,
    pub home: TeamId,
    pub away: TeamId,
    pub games: u8,
    /// League day of the first game, from 1.
    pub first_day: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScheduledGame {
    /// [`game_id`]`(season, n)`, `n` from 1 in order of day and then home club. The game's
    /// seed is `derive(season_seed, game_id)`.
    pub game_id: u32,
    pub day: u16,
    pub home: TeamId,
    pub away: TeamId,
    /// Index into [`Schedule::series`].
    pub series: u32,
}

/// A season's schedule. Stored once made and never recomputed (league-spec §2.2).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Schedule {
    pub season: i32,
    pub teams: u16,
    /// League days in the season, from 1.
    pub days: u16,
    pub rounds: u16,
    /// The attempt that made it (0: the first).
    pub attempt: u32,
    pub series: Vec<Series>,
    pub games: Vec<ScheduledGame>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScheduleError {
    /// The full schedule needs two leagues of three divisions of five.
    WrongShape,
    /// A club's rival is not a club of the other league that names it back.
    BadRival { team: TeamId },
    /// The rivals of one division are in more than one division of the other league.
    RivalsCrossDivisions,
    /// No valid schedule in [`MAX_ATTEMPTS`] attempts.
    NoneFound,
    /// A small league needs an even number of clubs, at least two.
    OddTeams,
    /// The league has names for at most this many clubs.
    TooManyClubs { most: u16 },
    /// A season has more games than there are game ids for one level (league-spec §4.5).
    TooManyGames { games: u32, most: u32 },
}

impl Schedule {
    /// Canonical digest: "one seed gives the same schedule hash everywhere".
    pub fn digest(&self) -> blake3::Hash {
        let mut e = crate::player::Enc::new();
        e.i32(self.season);
        e.u16(self.teams);
        e.u16(self.days);
        e.u16(self.rounds);
        e.u32(self.series.len() as u32);
        for s in &self.series {
            e.u16(s.round);
            e.u16(s.home);
            e.u16(s.away);
            e.u8(s.games);
            e.u16(s.first_day);
        }
        e.u32(self.games.len() as u32);
        for g in &self.games {
            e.u32(g.game_id);
            e.u16(g.day);
            e.u16(g.home);
            e.u16(g.away);
            e.u32(g.series);
        }
        e.digest()
    }

    /// The games of league day `day`, in game-id order.
    pub fn games_on(&self, day: u16) -> &[ScheduledGame] {
        let lo = self.games.partition_point(|g| g.day < day);
        let hi = self.games.partition_point(|g| g.day <= day);
        &self.games[lo..hi]
    }

    /// Fill `games` from `series`: numbers from 1 by day, then home club.
    fn list_games(&mut self) {
        let mut games: Vec<ScheduledGame> = self.series.iter().enumerate().flat_map(|(i, s)| (0..s.games as u16).map(move |k| ScheduledGame { game_id: 0, day: s.first_day + k, home: s.home, away: s.away, series: i as u32 })).collect();
        games.sort_by_key(|g| (g.day, g.home));
        for (i, g) in games.iter_mut().enumerate() {
            g.game_id = game_id(self.season, i as u32 + 1);
        }
        self.games = games;
    }
}

/// A series before it has a day: who, where, how long.
#[derive(Clone, Copy, Debug)]
struct Meet {
    home: TeamId,
    away: TeamId,
    games: u8,
}

/// A round before it has a place in the season.
#[derive(Clone, Debug)]
struct RoundPlan {
    meets: Vec<Meet>,
    /// Days the round lasts: the longest series in it.
    days: u8,
}

/// Clubs in slots `[league][block][place]`.
type Slots = [[[TeamId; 5]; 3]; 2];

fn meet(a: TeamId, b: TeamId, a_hosts: bool, games: u8) -> Meet {
    if a_hosts { Meet { home: a, away: b, games } } else { Meet { home: b, away: a, games } }
}

/// The clubs in slots `[league][block][place]`, a club and its rival at the same block and
/// place, or why the league cannot be put in slots.
fn slots(teams: &[Team]) -> Result<Slots, ScheduleError> {
    if teams.len() != 30 || teams.iter().enumerate().any(|(i, t)| t.id as usize != i || t.league > 1 || t.division > 2) {
        return Err(ScheduleError::WrongShape);
    }
    let mut out = [[[0; 5]; 3]; 2];
    for d in 0..3u8 {
        let of: Vec<&Team> = teams.iter().filter(|t| t.league == 0 && t.division == d).collect();
        if of.len() != 5 || teams.iter().filter(|t| t.league == 1 && t.division == d).count() != 5 {
            return Err(ScheduleError::WrongShape);
        }
        let mut rival_division = None;
        for (i, t) in of.iter().enumerate() {
            let r = teams.get(t.rival as usize).ok_or(ScheduleError::BadRival { team: t.id })?;
            if r.league != 1 || r.rival != t.id {
                return Err(ScheduleError::BadRival { team: t.id });
            }
            if *rival_division.get_or_insert(r.division) != r.division {
                return Err(ScheduleError::RivalsCrossDivisions);
            }
            out[0][d as usize][i] = t.id;
            out[1][d as usize][i] = r.id;
        }
    }
    if let Some(t) = teams.iter().find(|t| t.league == 1 && teams.get(t.rival as usize).is_none_or(|r| r.rival != t.id || r.league != 0)) {
        return Err(ScheduleError::BadRival { team: t.id });
    }
    Ok(out)
}

/// The 52 rounds of a full season (the module header has the design). `slot` is the plan:
/// who meets whom in which round. `venue` gives the orientations, which do not change with
/// the plan. `s` rotates the seven-game clubs; `flip` reverses every home and away.
fn full_rounds(venue: &Slots, slot: &Slots, s: usize, flip: bool) -> Vec<RoundPlan> {
    let mut rounds = Vec::with_capacity(52);
    // Each club's venue number (0 to 14 in its league; a club and its rival have one number)
    // and its venue place in its division (0 to 4).
    let mut number = [0usize; 30];
    for league in 0..2 {
        for b in 0..3 {
            for i in 0..5 {
                number[venue[league][b][i] as usize] = 5 * b + i;
            }
        }
    }
    // Interleague, not rivals: league 0's club hosts when the other club's venue number is 1
    // to 7 above his own, counting round the 15 numbers of a league.
    let inter = |b0: usize, i: usize, b1: usize, j: usize| {
        let (a, b) = (slot[0][b0][i], slot[1][b1][j]);
        let diff = (number[b as usize] + 15 - number[a as usize]) % 15;
        meet(a, b, (1..=7).contains(&diff) != flip, 3)
    };
    // Division rounds.
    for c in 1..=4usize {
        for a in 0..5usize {
            let mut meets = Vec::with_capacity(15);
            // `block` and `league` are also arguments of the plan, not only indexes.
            #[allow(clippy::needless_range_loop)]
            for block in 0..3 {
                for league in 0..2 {
                    // The club left over in this division.
                    let t = if league == 0 { a } else { (a + c) % 5 };
                    let p = |k: usize| (t + k) % 5;
                    // The three ways to pair the other four (as distances from t).
                    let pairs: [(usize, usize); 2] = match c {
                        1 | 2 => [(1, 4), (2, 3)],
                        3 => [(1, 2), (4, 3)],
                        _ => [(1, 3), (4, 2)],
                    };
                    for (u, v) in pairs {
                        let (x, y) = (p(u), p(v));
                        let (cx, cy) = (slot[league][block][x], slot[league][block][y]);
                        // The pair's four-game host: the club one or two venue places below
                        // the other (both are in one division, so the places differ).
                        let (px, py) = (number[cx as usize] % 5, number[cy as usize] % 5);
                        let (lo, hi) = if (py + 5 - px) % 5 <= 2 { (cx, cy) } else { (cy, cx) };
                        // `lo` hosts the four-game series (c = 1) and the earlier of the two
                        // rounds where a third club is left over; `hi` hosts the other two.
                        let lo_hosts = match c {
                            1 => true,
                            2 => false,
                            _ => {
                                // The two places left over when this pair meets outside c 1, 2.
                                let mid = (x + y) * 3 % 5; // (x + y) / 2 mod 5
                                let others: Vec<usize> = (0..5).filter(|k| *k != x && *k != y && *k != mid).collect();
                                t == others[0]
                            }
                        };
                        meets.push(meet(lo, hi, lo_hosts != flip, if c == 1 { 4 } else { 3 }));
                    }
                }
                meets.push(inter(block, a, block, (a + c) % 5));
            }
            rounds.push(RoundPlan { meets, days: if c == 1 { 4 } else { 3 } });
        }
    }
    // League rounds.
    for d in 0..3usize {
        for e in (0..3usize).filter(|e| *e != d) {
            // 0 when league 1's free block is the one after league 0's, else 1.
            let g = if e == (d + 1) % 3 { 0 } else { 1 };
            for q in 0..5usize {
                let mut meets = Vec::with_capacity(15);
                let long = q == (s + g) % 5;
                for (league, free) in [(0usize, d), (1usize, e)] {
                    let (x, y) = match free {
                        0 => (1, 2),
                        1 => (0, 2),
                        _ => (0, 1),
                    };
                    for i in 0..5 {
                        let j = (i + q) % 5;
                        // A seven-game pair: places differ by s (block x hosts the four-game
                        // series) or by s + 1 (block y hosts it); the pair's other series is
                        // at the other park. A club then hosts the four games of one of its
                        // two seven-game clubs in each division. These two series are not
                        // reversed by the season: in a cycle of five seasons a pair has seven
                        // games twice (at s = its difference, and at s one less), so the
                        // four-game host changes from the one to the other without it, and
                        // might not with it. A six-game pair has a series at each park every
                        // season.
                        let seven = q == s % 5 || q == (s + 1) % 5;
                        let x_hosts = if seven { g == 0 } else { ((i + q + g) % 2 == 0) != flip };
                        meets.push(meet(slot[league][x][i], slot[league][y][j], x_hosts, if long { 4 } else { 3 }));
                    }
                }
                for i in 0..5 {
                    meets.push(inter(d, i, e, (i + q) % 5));
                }
                rounds.push(RoundPlan { meets, days: if long { 4 } else { 3 } });
            }
        }
    }
    // Rival rounds: league 0 hosts the first.
    for r in 0..2 {
        let meets = (0..3).flat_map(|b| (0..5).map(move |i| (b, i))).map(|(b, i)| meet(slot[0][b][i], slot[1][b][i], (r == 0) != flip, 2)).collect();
        rounds.push(RoundPlan { meets, days: 2 });
    }
    rounds
}

fn pair_code(a: TeamId, b: TeamId) -> (TeamId, TeamId) {
    (a.min(b), a.max(b))
}

/// An order of the rounds in which no two clubs meet in rounds next to each other and no
/// club has more than [`MAX_SAME_VENUE`] series in a row at one kind of venue; `None` when
/// this draw runs into a dead end.
fn order_rounds(rounds: &[RoundPlan], teams: usize, r: &mut bb_math::KeyedRng) -> Option<Vec<usize>> {
    let pairs: Vec<Vec<(TeamId, TeamId)>> = rounds.iter().map(|p| p.meets.iter().map(|m| pair_code(m.home, m.away)).collect()).collect();
    let mut left: Vec<usize> = (0..rounds.len()).collect();
    shuffle(r, &mut left);
    let mut order = Vec::with_capacity(rounds.len());
    // Each club's run of series at one kind of venue: (at home, length).
    let mut run: Vec<(bool, u32)> = vec![(false, 0); teams];
    while !left.is_empty() {
        let ok: Vec<usize> = (0..left.len())
            .filter(|k| {
                let cand = &rounds[left[*k]];
                let clash = order.last().is_some_and(|last: &usize| pairs[*last].iter().any(|p| pairs[left[*k]].contains(p)));
                !clash && cand.meets.iter().all(|m| [(m.home, true), (m.away, false)].iter().all(|(t, home)| run[*t as usize].0 != *home || run[*t as usize].1 < MAX_SAME_VENUE))
            })
            .collect();
        if ok.is_empty() {
            return None;
        }
        let pick = left.swap_remove(ok[index(r, ok.len())]);
        for m in &rounds[pick].meets {
            for (t, home) in [(m.home, true), (m.away, false)] {
                let x = &mut run[t as usize];
                *x = if x.0 == home && x.1 > 0 { (home, x.1 + 1) } else { (home, 1) };
            }
        }
        order.push(pick);
    }
    Some(order)
}

/// Give the ordered rounds their days, with `off_days` league-wide off days spread evenly
/// between rounds.
fn lay_out(season: i32, teams: u16, attempt: u32, rounds: &[RoundPlan], order: &[usize], off_days: usize) -> Schedule {
    let mut series = Vec::new();
    let mut day = 1u16;
    let gaps = order.len().saturating_sub(1).max(1);
    for (n, r) in order.iter().enumerate() {
        let plan = &rounds[*r];
        for m in &plan.meets {
            series.push(Series { round: n as u16, home: m.home, away: m.away, games: m.games, first_day: day });
        }
        day += plan.days as u16;
        // An off day after this round when the even spread steps here.
        if n + 1 < order.len() && (n + 1) * off_days / gaps > n * off_days / gaps {
            day += 1;
        }
    }
    let mut s = Schedule { season, teams, days: day - 1, rounds: order.len() as u16, attempt, series, games: Vec::new() };
    s.list_games();
    s
}

/// The clubs of `base` in other slots: the blocks, and the places inside each block, in an
/// order drawn from `r`. A club and its rival stay at one block and place.
fn redraw(base: &Slots, r: &mut bb_math::KeyedRng) -> Slots {
    let mut blocks = [0usize, 1, 2];
    shuffle(r, &mut blocks);
    let mut slot = [[[0; 5]; 3]; 2];
    for b in 0..3 {
        let mut places = [0usize, 1, 2, 3, 4];
        shuffle(r, &mut places);
        for i in 0..5 {
            for league in 0..2 {
                slot[league][b][i] = base[league][blocks[b]][places[i]];
            }
        }
    }
    slot
}

/// Each club's venue slot for the life of the league, drawn once from the league seed and
/// never again. The venue slots give only orientations (who hosts), and those reverse each
/// season, so "the other park each year" is a rule of the real clubs.
fn league_slots(teams: &[Team], seeds: &Seeds) -> Result<Slots, ScheduleError> {
    let base = slots(teams)?;
    Ok(redraw(&base, &mut rng(seeds.stream(), Purpose::ScheduleBuild, 0, 3, 0)))
}

/// Seasons in a cycle of the plan: every pair of one league and different divisions has
/// seven games in two seasons of a cycle.
pub const CYCLE: i32 = 5;

/// The plan slots of the cycle that holds `season`, and the season's `s`. Both are drawn for
/// the cycle (seasons 1 to 5, 6 to 10, …): the slots say who meets whom, and the cycle uses
/// `s` = 0 to 4 once each in a drawn order. A new cycle therefore gives a club other
/// seven-game clubs, in another order, and no cycle is a copy of the one before.
fn cycle_plan(teams: &[Team], seeds: &Seeds, season: i32) -> Result<(Slots, usize), ScheduleError> {
    let base = slots(teams)?;
    let cycle = (season - 1).div_euclid(CYCLE);
    let mut r = rng(seeds.stream(), Purpose::ScheduleBuild, cycle as u32, 4, 0);
    let slot = redraw(&base, &mut r);
    let mut order = [0usize, 1, 2, 3, 4];
    shuffle(&mut r, &mut order);
    Ok((slot, order[(season - 1).rem_euclid(CYCLE) as usize]))
}

/// The 52 rounds of `season`, in the order of the plan (not the order of play).
fn season_rounds(teams: &[Team], seeds: &Seeds, season: i32) -> Result<Vec<RoundPlan>, ScheduleError> {
    let venue = league_slots(teams, seeds)?;
    let (slot, s) = cycle_plan(teams, seeds, season)?;
    Ok(full_rounds(&venue, &slot, s, season.rem_euclid(2) == 1))
}

/// The 162-game schedule of `season` for a full-size league (league-spec §2.2). The same
/// league seed, season and clubs give the same schedule. Each year every home and away of
/// the real clubs reverses (the venue slots, [`league_slots`]); the seven-game clubs rotate
/// inside a cycle of five seasons and are drawn again for the next cycle ([`cycle_plan`]).
pub fn full_season(teams: &[Team], seeds: &Seeds, season: i32) -> Result<Schedule, ScheduleError> {
    // The season's plan is fixed by the slots and the season number; only the order of the
    // rounds is drawn, attempt by attempt.
    let rounds = season_rounds(teams, seeds, season)?;
    for attempt in 0..MAX_ATTEMPTS {
        let mut r = rng(seeds.stream(), Purpose::ScheduleBuild, season as u32, 0, attempt);
        let Some(order) = order_rounds(&rounds, 30, &mut r) else { continue };
        let schedule = lay_out(season, 30, attempt, &rounds, &order, LEAGUE_OFF_DAYS);
        if validate_full(&schedule, teams).is_ok() {
            return Ok(schedule);
        }
    }
    Err(ScheduleError::NoneFound)
}

/// A small league's schedule: `teams` clubs (even), `games` games each, as a repeated round
/// robin of three-game series with home and away turned about each time round; the last
/// round is two or four games long when `games` is not a multiple of three. An off day
/// follows every second round.
pub fn small_season(teams: u16, games: u16, seeds: &Seeds, season: i32) -> Result<Schedule, ScheduleError> {
    if teams < 2 || !teams.is_multiple_of(2) {
        return Err(ScheduleError::OddTeams);
    }
    let n = teams as usize;
    // Series lengths, round by round.
    let mut lengths = vec![3u8; games as usize / 3];
    match games % 3 {
        1 if !lengths.is_empty() => *lengths.last_mut().unwrap() = 4,
        1 => lengths.push(1),
        2 => lengths.push(2),
        _ => {}
    }
    let mut r = rng(seeds.stream(), Purpose::ScheduleBuild, season as u32, 1, 0);
    let mut label: Vec<TeamId> = (0..teams).collect();
    shuffle(&mut r, &mut label);
    let flip = season.rem_euclid(2) == 1;
    let rounds: Vec<RoundPlan> = lengths
        .iter()
        .enumerate()
        .map(|(k, len)| {
            // The circle method: place n − 1 stays, the others turn one step a round.
            let turn = k % (n - 1);
            let lap = k / (n - 1);
            let at = |p: usize| if p == n - 1 { label[n - 1] } else { label[(p + turn) % (n - 1)] };
            let meets = (0..n / 2)
                .map(|p| {
                    let (a, b) = (at(p), at(n - 1 - p));
                    // The fixed club alternates; the others take turns by place.
                    let a_hosts = if p == 0 { turn.is_multiple_of(2) } else { p.is_multiple_of(2) };
                    meet(a, b, (a_hosts != (lap % 2 == 1)) != flip, *len)
                })
                .collect();
            RoundPlan { meets, days: *len }
        })
        .collect();
    let order: Vec<usize> = (0..rounds.len()).collect();
    let schedule = lay_out(season, teams, 0, &rounds, &order, rounds.len().saturating_sub(1) / 2);
    Ok(schedule)
}

/// The facts of a schedule that both validators read, per club.
struct Tally {
    games: Vec<u32>,
    home: Vec<u32>,
    /// `[club][opponent]`: games, and games at home.
    versus: Vec<Vec<(u32, u32)>>,
    longest_run: Vec<u32>,
    off_days: Vec<u32>,
}

/// The checks every schedule must pass, whatever its size. Returns the tally for the
/// size-specific checks, or the faults found.
fn validate_common(s: &Schedule, teams: usize, series_len: std::ops::RangeInclusive<u8>, faults: &mut Vec<String>) -> Tally {
    let mut t = Tally { games: vec![0; teams], home: vec![0; teams], versus: vec![vec![(0, 0); teams]; teams], longest_run: vec![0; teams], off_days: vec![0; teams] };
    let days = s.days as usize;
    let mut plays = vec![vec![false; days + 2]; teams];
    let mut per_series = vec![0u32; s.series.len()];
    if s.teams as usize != teams {
        faults.push(format!("the schedule is for {} clubs, the league has {teams}", s.teams));
    }
    for (i, x) in s.series.iter().enumerate() {
        if x.home == x.away || x.home as usize >= teams || x.away as usize >= teams {
            faults.push(format!("series {i}: clubs {} and {}", x.home, x.away));
            return t;
        }
        if !series_len.contains(&x.games) {
            faults.push(format!("series {i} has {} games", x.games));
        }
        if x.first_day < 1 || x.first_day as usize + x.games as usize - 1 > days {
            faults.push(format!("series {i} runs outside the season"));
            return t;
        }
    }
    for (i, g) in s.games.iter().enumerate() {
        if g.game_id != game_id(s.season, i as u32 + 1) || i as u32 >= REGULAR_N_MAX {
            faults.push(format!("game ids are not the season's 1, 2, 3, … in order (place {i} has id {})", g.game_id));
        }
        if i > 0 && (s.games[i - 1].day, s.games[i - 1].home) >= (g.day, g.home) {
            faults.push(format!("game {} is out of order (day, then home club)", g.game_id));
        }
        let Some(x) = s.series.get(g.series as usize) else {
            faults.push(format!("game {} names no series", g.game_id));
            continue;
        };
        if (g.home, g.away) != (x.home, x.away) || g.day < x.first_day || g.day >= x.first_day + x.games as u16 {
            faults.push(format!("game {} does not fit its series", g.game_id));
            continue;
        }
        per_series[g.series as usize] += 1;
        for (club, other, home) in [(g.home, g.away, true), (g.away, g.home, false)] {
            let (c, o) = (club as usize, other as usize);
            if plays[c][g.day as usize] {
                faults.push(format!("club {club} plays twice on day {}", g.day));
            }
            plays[c][g.day as usize] = true;
            t.games[c] += 1;
            t.home[c] += home as u32;
            t.versus[c][o].0 += 1;
            t.versus[c][o].1 += home as u32;
        }
    }
    for (i, x) in s.series.iter().enumerate() {
        // One game on each of its days (two on a day was caught above).
        if per_series[i] != x.games as u32 {
            faults.push(format!("series {i} has {} of its {} games", per_series[i], x.games));
        }
    }
    for (c, club_days) in plays.iter().enumerate().take(teams) {
        let mut run = 0;
        for played in &club_days[1..=days] {
            if *played {
                run += 1;
                t.longest_run[c] = t.longest_run[c].max(run);
            } else {
                run = 0;
                t.off_days[c] += 1;
            }
        }
        if t.longest_run[c] > MAX_DAYS_IN_A_ROW {
            faults.push(format!("club {c} plays {} days in a row", t.longest_run[c]));
        }
    }
    // Rounds: a club is in at most one series of a round, a round's series do not overlap
    // the next round's days, and no two clubs meet in rounds next to each other.
    let rounds = s.rounds as usize;
    let mut in_round: Vec<Vec<(TeamId, TeamId)>> = vec![Vec::new(); rounds];
    let mut span = vec![(u16::MAX, 0u16); rounds];
    for x in &s.series {
        let Some(list) = in_round.get_mut(x.round as usize) else {
            faults.push(format!("a series names round {}", x.round));
            continue;
        };
        list.push(pair_code(x.home, x.away));
        let sp = &mut span[x.round as usize];
        *sp = (sp.0.min(x.first_day), sp.1.max(x.first_day + x.games as u16 - 1));
    }
    for n in 0..rounds {
        let mut clubs: Vec<TeamId> = in_round[n].iter().flat_map(|p| [p.0, p.1]).collect();
        clubs.sort_unstable();
        if clubs.windows(2).any(|w| w[0] == w[1]) {
            faults.push(format!("a club has two series in round {n}"));
        }
        if n > 0 {
            if span[n].0 <= span[n - 1].1 {
                faults.push(format!("round {n} starts before round {} ends", n - 1));
            }
            if in_round[n].iter().any(|p| in_round[n - 1].contains(p)) {
                faults.push(format!("two clubs meet in rounds {} and {n}, one after the other", n - 1));
            }
        }
    }
    t
}

/// Is this a good full-size schedule (league-spec §2.2 item 2)? `Err` lists every fault.
///
/// Good means: 162 games and 81 at home for every club; 13 games against each division
/// rival (26 at home in all: 7, 7, 6, 6); in his league's other divisions six clubs at 6
/// games (3 at home) and four at 7 (14 at home in all, the four being two in each division);
/// 3 games against each club of the other league but his rival, 4 against the rival (23 at
/// home in all, 2 against the rival); a division pair plays series of 3, 3, 3 and 4, a
/// seven-game pair 3 and 4, a six-game pair 3 and 3, a rival pair 2 and 2, each club hosting
/// half of the series; every club plays one series in every round, so every round has an odd
/// number of interleague series; never two games in a day; at most 13 days in a row; 22 to
/// 24 off days; no two clubs meet in rounds next to each other; no more than
/// [`MAX_SAME_VENUE`] series in a row at home or away.
pub fn validate_full(s: &Schedule, teams: &[Team]) -> Result<(), Vec<String>> {
    let mut f = Vec::new();
    let n = teams.len();
    let t = validate_common(s, n, 2..=4, &mut f);
    if !f.is_empty() {
        return Err(f);
    }
    // Series lengths and hosts of each pair.
    let mut pair_series: std::collections::BTreeMap<(TeamId, TeamId), Vec<(u8, TeamId)>> = Default::default();
    for x in &s.series {
        pair_series.entry(pair_code(x.home, x.away)).or_default().push((x.games, x.home));
    }
    for c in teams {
        let i = c.id as usize;
        let name = &c.abbr;
        if t.games[i] != 162 || t.home[i] != 81 {
            f.push(format!("{name}: {} games, {} at home", t.games[i], t.home[i]));
        }
        if !(OFF_DAYS.0..=OFF_DAYS.1).contains(&t.off_days[i]) {
            f.push(format!("{name}: {} off days", t.off_days[i]));
        }
        let (mut div_home, mut six, mut seven, mut seven_home, mut inter_home) = (0, 0, 0, 0, 0);
        let mut seven_by_division = [0u32; 3];
        for o in teams.iter().filter(|o| o.id != c.id) {
            let (games, home) = t.versus[i][o.id as usize];
            let mut lens: Vec<u8> = pair_series.get(&pair_code(c.id, o.id)).map(|v| v.iter().map(|x| x.0).collect()).unwrap_or_default();
            lens.sort_unstable();
            let hosted = pair_series.get(&pair_code(c.id, o.id)).map_or(0, |v| v.iter().filter(|x| x.1 == c.id).count());
            let what = if o.league != c.league {
                inter_home += home;
                if o.id == c.rival {
                    if lens != [2, 2] || home != 2 {
                        f.push(format!("{name} v rival {}: series {lens:?}, {home} at home", o.abbr));
                    }
                    continue;
                }
                if lens != [3] {
                    f.push(format!("{name} v {}: series {lens:?}, want one of 3", o.abbr));
                }
                continue;
            } else if o.division == c.division {
                div_home += home;
                (games == 13 && lens == [3, 3, 3, 4] && hosted == 2, "3, 3, 3, 4 with two hosted")
            } else if games == 6 {
                six += 1;
                (lens == [3, 3] && home == 3, "3, 3 with one hosted")
            } else {
                seven += 1;
                seven_home += home;
                seven_by_division[o.division as usize] += 1;
                (games == 7 && lens == [3, 4] && hosted == 1, "3, 4 with one hosted")
            };
            if !what.0 {
                f.push(format!("{name} v {}: {games} games, series {lens:?}, {hosted} hosted; want {}", o.abbr, what.1));
            }
        }
        if div_home != 26 {
            f.push(format!("{name}: {div_home} home games in the division, want 26"));
        }
        if six != 6 || seven != 4 || seven_home != 14 || seven_by_division.iter().any(|k| *k != 0 && *k != 2) {
            f.push(format!("{name}: {six} six-game clubs, {seven} seven-game clubs ({seven_home} at home, by division {seven_by_division:?})"));
        }
        if inter_home != 23 {
            f.push(format!("{name}: {inter_home} interleague home games, want 23"));
        }
    }
    // Every club is in every round; so the interleague count of a round is odd.
    let mut venue: Vec<Vec<Option<bool>>> = vec![vec![None; n]; s.rounds as usize];
    for x in &s.series {
        venue[x.round as usize][x.home as usize] = Some(true);
        venue[x.round as usize][x.away as usize] = Some(false);
    }
    for (r, v) in venue.iter().enumerate() {
        if v.iter().any(|x| x.is_none()) {
            f.push(format!("round {r}: a club has no series"));
        }
        let inter = s.series.iter().filter(|x| x.round as usize == r && teams[x.home as usize].league != teams[x.away as usize].league).count();
        if inter % 2 == 0 {
            f.push(format!("round {r}: {inter} interleague series (an even number)"));
        }
    }
    for c in 0..n {
        let (mut last, mut run) = (None, 0);
        for v in &venue {
            run = if v[c] == last { run + 1 } else { 1 };
            last = v[c];
            if run > MAX_SAME_VENUE && last.is_some() {
                f.push(format!("{}: {run} series in a row {}", teams[c].abbr, if last == Some(true) { "at home" } else { "away" }));
                break;
            }
        }
    }
    if f.is_empty() { Ok(()) } else { Err(f) }
}

/// Is this a good small-league schedule? Every club plays `games` games, near half of them
/// at home (within six), never two in a day, at most 13 days in a row, and no two clubs
/// meet in rounds next to each other (leagues of four or more).
pub fn validate_small(s: &Schedule, teams: u16, games: u16) -> Result<(), Vec<String>> {
    let mut f = Vec::new();
    let t = validate_common(s, teams as usize, 1..=4, &mut f);
    if teams == 2 {
        f.retain(|x| !x.contains("one after the other"));
    }
    for c in 0..teams as usize {
        if t.games.get(c).copied().unwrap_or(0) != games as u32 {
            f.push(format!("club {c}: {} games, want {games}", t.games[c]));
        }
        if (t.home[c] as i64 * 2 - games as i64).abs() > 12 {
            f.push(format!("club {c}: {} of {games} games at home", t.home[c]));
        }
    }
    if f.is_empty() { Ok(()) } else { Err(f) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::teams::default_teams;

    /// League-spec §2.2 item 3: 20 seeds pass the validator, and a seed gives one schedule.
    #[test]
    fn twenty_seeds_make_valid_full_schedules() {
        let teams = default_teams();
        let mut digests = std::collections::BTreeSet::new();
        let mut worst = 0;
        for seed in 0..20u64 {
            let s = full_season(&teams, &Seeds::new(seed), 1).unwrap_or_else(|e| panic!("seed {seed}: {e:?}"));
            assert_eq!(validate_full(&s, &teams), Ok(()), "seed {seed}");
            assert_eq!(s.games.len(), 2430);
            assert_eq!(s.series.len(), 780);
            assert_eq!(s.rounds, 52);
            assert_eq!(s.days, 185);
            assert_eq!(s.series.iter().filter(|x| x.games == 4).count(), 120);
            assert_eq!(s.series.iter().filter(|x| x.games == 2).count(), 30);
            worst = worst.max(s.attempt);
            assert!(digests.insert(*s.digest().as_bytes()), "two seeds gave one schedule");
        }
        let again = full_season(&teams, &Seeds::new(7), 1).unwrap();
        assert!(digests.contains(again.digest().as_bytes()));
        println!("most attempts needed: {}", worst + 1);
    }

    /// Each season everything reverses and the seven-game clubs rotate (league-spec §2.2).
    #[test]
    fn seasons_reverse_and_rotate() {
        let teams = default_teams();
        let seeds = Seeds::new(3);
        let seven = |s: &Schedule| -> std::collections::BTreeSet<(TeamId, TeamId)> {
            let mut games: std::collections::BTreeMap<(TeamId, TeamId), u32> = Default::default();
            for g in &s.games {
                *games.entry(pair_code(g.home, g.away)).or_default() += 1;
            }
            games.into_iter().filter(|(_, n)| *n == 7).map(|(p, _)| p).collect()
        };
        let (a, b) = (full_season(&teams, &seeds, 1).unwrap(), full_season(&teams, &seeds, 2).unwrap());
        assert_eq!(validate_full(&b, &teams), Ok(()));
        assert_eq!(seven(&a).len(), 60);
        assert_ne!(seven(&a), seven(&b), "the seven-game clubs did not rotate");
        // The plan with fixed labels: every home and away reverses, but the two series of a
        // seven-game pair (whose four-game host changes with the rotation).
        let slot = slots(&teams).unwrap();
        let (p, q) = (full_rounds(&slot, &slot, 0, false), full_rounds(&slot, &slot, 0, true));
        let sevens = seven(&lay_out(1, 30, 0, &p, &(0..p.len()).collect::<Vec<_>>(), LEAGUE_OFF_DAYS));
        assert_eq!(sevens.len(), 60);
        let mut kept = 0;
        for (x, y) in p.iter().zip(&q) {
            for (m, k) in x.meets.iter().zip(&y.meets) {
                if sevens.contains(&pair_code(m.home, m.away)) {
                    assert_eq!((m.home, m.away, m.games), (k.home, k.away, k.games));
                    kept += 1;
                } else {
                    assert_eq!((m.home, m.away, m.games), (k.away, k.home, k.games));
                }
            }
        }
        assert_eq!(kept, 120);
    }

    /// GitHub issue 8, item 3: the yearly rules hold for the real clubs, in the schedules as
    /// generated. Over ten seasons of one league (two cycles): a pair of different leagues
    /// that are not rivals plays its one series at the other park each year; a division pair
    /// changes its seven-and-six split of home games each year; a pair of one league and
    /// different divisions has seven games in two seasons of each cycle and six in the other
    /// three; and a club's opponents and its game ids are the season's.
    #[test]
    fn the_yearly_rules_hold_for_the_real_clubs() {
        let teams = default_teams();
        let seeds = Seeds::new(1);
        let years: Vec<Schedule> = (1..=10).map(|y| full_season(&teams, &seeds, y).unwrap()).collect();
        // (games, games at the lower-numbered club) of each pair, each year.
        let tally: Vec<std::collections::BTreeMap<(TeamId, TeamId), (u32, u32)>> = years
            .iter()
            .map(|s| {
                let mut m: std::collections::BTreeMap<(TeamId, TeamId), (u32, u32)> = Default::default();
                for g in &s.games {
                    let e = m.entry(pair_code(g.home, g.away)).or_default();
                    e.0 += 1;
                    e.1 += (g.home == g.home.min(g.away)) as u32;
                }
                m
            })
            .collect();
        let (mut inter, mut division, mut league) = (0, 0, 0);
        for a in &teams {
            for b in teams.iter().filter(|b| b.id > a.id) {
                let of: Vec<(u32, u32)> = tally.iter().map(|m| m[&(a.id, b.id)]).collect();
                if a.league != b.league && a.rival != b.id {
                    inter += 1;
                    assert!(of.iter().all(|x| x.0 == 3 && (x.1 == 0 || x.1 == 3)), "{} v {}: {of:?}", a.abbr, b.abbr);
                    assert!(of.windows(2).all(|w| w[0].1 != w[1].1), "{} v {} played at one park two years in a row: {of:?}", a.abbr, b.abbr);
                } else if a.league != b.league {
                    assert!(of.iter().all(|x| *x == (4, 2)), "rivals {} v {}: {of:?}", a.abbr, b.abbr);
                } else if a.division == b.division {
                    division += 1;
                    assert!(of.iter().all(|x| x.0 == 13 && (x.1 == 6 || x.1 == 7)), "{} v {}: {of:?}", a.abbr, b.abbr);
                    assert!(of.windows(2).all(|w| w[0].1 != w[1].1), "{} v {}: the same club had seven home games two years in a row: {of:?}", a.abbr, b.abbr);
                } else {
                    league += 1;
                    for of in of.chunks(CYCLE as usize) {
                        let sevens = of.iter().filter(|x| x.0 == 7).count();
                        assert!(of.iter().all(|x| x.0 == 6 || x.0 == 7) && sevens == 2, "{} v {}: seven games in {sevens} seasons of a cycle: {of:?}", a.abbr, b.abbr);
                        // Six games: three at each park. Seven: four at one park, and over
                        // the cycle's two seven-game seasons each club has the four once.
                        assert!(of.iter().filter(|x| x.0 == 6).all(|x| x.1 == 3));
                        let fours: Vec<u32> = of.iter().filter(|x| x.0 == 7).map(|x| x.1).collect();
                        assert!(fours == [3, 4] || fours == [4, 3], "{} v {}: {of:?}", a.abbr, b.abbr);
                    }
                }
            }
        }
        assert_eq!((inter, division, league), (210, 60, 150));
        // Game ids are the season's (league-spec §4.5): season × 100,000 + 1, 2, 3, …
        for (y, s) in years.iter().enumerate() {
            assert_eq!(validate_full(s, &teams), Ok(()));
            assert!(s.games.iter().enumerate().all(|(i, g)| g.game_id == (y as u32 + 1) * 100_000 + i as u32 + 1 && !is_farm(g.game_id) && !is_playoff(g.game_id)));
        }
        assert!(is_farm(game_id(3, FARM_N)) && is_farm(game_id(3, FARM_N_MAX)) && !is_farm(game_id(3, PLAYOFF_N)));
        assert!(is_playoff(game_id(3, PLAYOFF_N)) && !is_playoff(game_id(3, REGULAR_N_MAX)) && game_season(game_id(3, 7)) == 3 && game_n(game_id(3, 7)) == 7);
    }

    /// Owner ruling of 2026-12-14: the opponent pattern must not repeat every five seasons.
    /// Over 60 seasons (twelve cycles) of three leagues: no two cycles give the clubs the
    /// same seven-game clubs, in any order of their seasons; no season's seven-game pairs
    /// are the pairs of the season five years before; and over the 60 seasons every pair of
    /// one league and different divisions has seven games in 24.
    #[test]
    fn the_seven_game_clubs_do_not_repeat_from_cycle_to_cycle() {
        use std::collections::{BTreeMap, BTreeSet};
        let teams = default_teams();
        for seed in [1u64, 2, 3] {
            let seeds = Seeds::new(seed);
            let sevens: Vec<BTreeSet<(TeamId, TeamId)>> = (1..=60)
                .map(|y| {
                    let mut games: BTreeMap<(TeamId, TeamId), u32> = Default::default();
                    for m in season_rounds(&teams, &seeds, y).unwrap().iter().flat_map(|r| &r.meets) {
                        *games.entry(pair_code(m.home, m.away)).or_default() += m.games as u32;
                    }
                    games.into_iter().filter(|(_, n)| *n == 7).map(|(p, _)| p).collect()
                })
                .collect();
            assert!(sevens.iter().all(|s| s.len() == 60));
            assert!((5..60).all(|y| sevens[y] != sevens[y - 5]), "seed {seed}: a season has the seven-game pairs of five years before");
            let cycles: BTreeSet<BTreeSet<&BTreeSet<(TeamId, TeamId)>>> = sevens.chunks(5).map(|c| c.iter().collect()).collect();
            assert_eq!(cycles.len(), 12, "seed {seed}: two cycles are the same");
            let mut count: BTreeMap<(TeamId, TeamId), u32> = Default::default();
            for p in sevens.iter().flatten() {
                *count.entry(*p).or_default() += 1;
            }
            assert!(count.len() == 150 && count.values().all(|n| *n == 24), "seed {seed}");
            // A club's four seven-game clubs of a season: how many different sets it meets.
            let mut sets: BTreeSet<Vec<TeamId>> = Default::default();
            for s in &sevens {
                sets.insert(s.iter().filter(|p| p.0 == 0 || p.1 == 0).map(|p| p.0.max(p.1)).collect());
            }
            println!("seed {seed}: club 0 has {} different sets of four seven-game clubs in 60 seasons", sets.len());
        }
    }

    /// The validator is the specification: it refuses schedules that break a rule.
    #[test]
    fn the_validator_refuses_broken_schedules() {
        let teams = default_teams();
        let good = full_season(&teams, &Seeds::new(1), 1).unwrap();
        // A series moved to another park.
        let mut s = good.clone();
        let x = &mut s.series[0];
        (x.home, x.away) = (x.away, x.home);
        s.list_games();
        assert!(validate_full(&s, &teams).is_err());
        // A series a game longer: two games in a day or a club over 162.
        let mut s = good.clone();
        s.series[5].games += 1;
        s.list_games();
        assert!(validate_full(&s, &teams).is_err());
        // Two rounds on the same days.
        let mut s = good.clone();
        let first = s.series.iter().find(|x| x.round == 1).unwrap().first_day;
        let back = first - s.series[0].first_day;
        for x in s.series.iter_mut().filter(|x| x.round == 1) {
            x.first_day -= back;
        }
        s.list_games();
        assert!(validate_full(&s, &teams).is_err());
        // Game ids out of order.
        let mut s = good.clone();
        s.games.swap(0, 1);
        assert!(validate_full(&s, &teams).is_err());
        // Rivals that cross divisions cannot be scheduled by this generator.
        let mut t = teams.clone();
        let (a, b) = (t[0].rival, t[5].rival);
        (t[0].rival, t[5].rival) = (b, a);
        (t[a as usize].rival, t[b as usize].rival) = (5, 0);
        assert_eq!(full_season(&t, &Seeds::new(1), 1), Err(ScheduleError::RivalsCrossDivisions));
        // Rivals changed inside a division are fine.
        let mut t = teams.clone();
        let (a, b) = (t[0].rival, t[1].rival);
        (t[0].rival, t[1].rival) = (b, a);
        (t[a as usize].rival, t[b as usize].rival) = (1, 0);
        let s = full_season(&t, &Seeds::new(1), 1).unwrap();
        assert_eq!(validate_full(&s, &t), Ok(()));
    }

    #[test]
    fn small_leagues_get_valid_schedules() {
        for (teams, games) in [(2u16, 6u16), (4, 12), (4, 10), (6, 20), (8, 40), (8, 42), (10, 162)] {
            for season in [1, 2] {
                let s = small_season(teams, games, &Seeds::new(5), season).unwrap();
                assert_eq!(validate_small(&s, teams, games), Ok(()), "{teams} clubs, {games} games");
                assert_eq!(s.games.len(), (teams as usize * games as usize) / 2);
            }
        }
        assert_eq!(small_season(5, 10, &Seeds::new(5), 1), Err(ScheduleError::OddTeams));
    }

    #[test]
    fn games_on_a_day_are_found() {
        let s = small_season(4, 12, &Seeds::new(1), 1).unwrap();
        let total: usize = (1..=s.days).map(|d| s.games_on(d).len()).sum();
        assert_eq!(total, s.games.len());
        assert!(s.games_on(1).iter().all(|g| g.day == 1) && s.games_on(1).len() == 2);
        assert!(s.games_on(s.days + 1).is_empty());
    }
}
