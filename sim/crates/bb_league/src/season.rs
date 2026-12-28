//! A season: the league's clubs play their schedule day by day, then the playoffs
//! (league-spec §2.3, §2.4; build step B1, "first bare season": no money, moves or farm).
//!
//! **One league day** ([`League::play_day`]): each club's starter is the next in its turn;
//! the day's games run in parallel, each from its own seed `derive(season_seed, game_id)`;
//! the results merge in game-id order at the day barrier. Thread count and timing cannot
//! change a result.
//!
//! **Stats come from event logs** (D9): each game's box score is read from its log by
//! `bb_stats`, and season lines are sums of box-score lines. A game not played has no stats.
//! The game has one pitcher a side today, so a pitcher's line is the other side's batting
//! line against him, and he gets the win or the loss.
//!
//! Not here yet: the 26-man roster, substitutions, rest and load (PLAN M6; league-spec
//! §10.2 item 2), parks, and saving (B2).

use crate::bootstrap::{BootConfig, Person, startup_with_fog};
use crate::codec::{Dec, DecodeError};
use crate::develop::DevConfig;
use crate::generate::GenConfig;
use crate::farm::Farm;
use crate::lineup::{Lineup, auto_active_seen, auto_lineup_seen};
use crate::player::{Enc, PlayerId, TeamId};
use crate::runner::par_map;
use crate::schedule::{FARM_N, PLAYOFF_N, REGULAR_N_MAX, Schedule, ScheduleError, full_season, game_id, is_farm, small_season};
use crate::stream::{Seeds, rng};
use crate::teams::{Team, default_teams, small_teams};
use crate::value::ValueModel;
use bb_game::spec::GameSpec;
use bb_game::weather::Conditions;
use bb_math::Purpose;
use std::collections::BTreeMap;

/// A batter's season line (sums of box-score lines).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BatStat {
    pub g: u32,
    pub pa: u32,
    pub ab: u32,
    pub h: u32,
    pub doubles: u32,
    pub triples: u32,
    pub hr: u32,
    pub runs: u32,
    pub rbi: u32,
    pub bb: u32,
    pub k: u32,
    pub hbp: u32,
    pub sf: u32,
}

impl BatStat {
    pub fn avg(&self) -> f64 {
        self.h as f64 / self.ab.max(1) as f64
    }
    pub fn obp(&self) -> f64 {
        (self.h + self.bb + self.hbp) as f64 / (self.ab + self.bb + self.hbp + self.sf).max(1) as f64
    }
    pub fn slg(&self) -> f64 {
        (self.h + self.doubles + 2 * self.triples + 3 * self.hr) as f64 / self.ab.max(1) as f64
    }
    pub fn ops(&self) -> f64 {
        self.obp() + self.slg()
    }
    fn add(&mut self, o: &BatStat) {
        self.g += o.g;
        self.pa += o.pa;
        self.ab += o.ab;
        self.h += o.h;
        self.doubles += o.doubles;
        self.triples += o.triples;
        self.hr += o.hr;
        self.runs += o.runs;
        self.rbi += o.rbi;
        self.bb += o.bb;
        self.k += o.k;
        self.hbp += o.hbp;
        self.sf += o.sf;
    }
}

/// One pitcher's work in one game, for his load across days (league-spec §3.3): read from
/// the game's log, so a reloaded league rebuilds it exactly (D9).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Outing {
    pub day: u16,
    pub game_id: u32,
    /// Effort, pitch-equivalents (agent-models §2.5).
    pub effort: f64,
    pub pitches: u16,
}

/// A pitcher's season line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PitchStat {
    pub g: u32,
    pub w: u32,
    pub l: u32,
    pub outs: u32,
    pub bf: u32,
    pub h: u32,
    pub runs: u32,
    pub bb: u32,
    pub k: u32,
    pub hr: u32,
    pub hbp: u32,
    pub pitches: u32,
}

impl PitchStat {
    /// Runs allowed per nine innings (earned runs wait for the scorer's errors).
    pub fn ra9(&self) -> f64 {
        27.0 * self.runs as f64 / self.outs.max(1) as f64
    }
    /// Innings in the box-score style: 7.1 is seven innings and one out.
    pub fn innings(&self) -> String {
        format!("{}.{}", self.outs / 3, self.outs % 3)
    }
    fn add(&mut self, o: &PitchStat) {
        self.g += o.g;
        self.w += o.w;
        self.l += o.l;
        self.outs += o.outs;
        self.bf += o.bf;
        self.h += o.h;
        self.runs += o.runs;
        self.bb += o.bb;
        self.k += o.k;
        self.hr += o.hr;
        self.hbp += o.hbp;
        self.pitches += o.pitches;
    }
}

/// A fielder's season line, from the logs (league-spec §2.4 item 3; `honors`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldStat {
    /// Games in the field.
    pub g: u32,
    /// Balls the other side put in play in those games (fair, or caught foul).
    pub chances: u32,
    /// Of those, the ones he was the first to handle and that put a runner out.
    pub plays: u32,
}

impl FieldStat {
    fn add(&mut self, o: &FieldStat) {
        self.g += o.g;
        self.chances += o.chances;
        self.plays += o.plays;
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub bat: BTreeMap<PlayerId, BatStat>,
    pub pit: BTreeMap<PlayerId, PitchStat>,
    pub field: BTreeMap<PlayerId, FieldStat>,
    /// The same lines by the position he played (1 to 9): a Gold Glove goes by the position
    /// played, not by the role the player was generated with. Not in the day digest: it is
    /// made from the same logs as `field`.
    pub field_at: BTreeMap<(PlayerId, u8), FieldStat>,
}

impl Stats {
    /// Add one game's fielding line of `id` at `position`.
    pub fn add_fielding(&mut self, id: PlayerId, position: u8, line: &FieldStat) {
        self.field.entry(id).or_default().add(line);
        self.field_at.entry((id, position)).or_default().add(line);
    }
}

/// A club's record.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClubRecord {
    pub w: u32,
    pub l: u32,
    pub rs: u32,
    pub ra: u32,
    pub home_w: u32,
    pub home_l: u32,
}

impl ClubRecord {
    pub fn pct(&self) -> f64 {
        if self.w + self.l == 0 { 0.5 } else { self.w as f64 / (self.w + self.l) as f64 }
    }
}

/// What the league keeps of a played game. The log itself is kept by the save (B2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameRecord {
    pub weather: Option<bb_stats::GameWeather>,
    pub game_id: u32,
    pub day: u16,
    pub home: TeamId,
    pub away: TeamId,
    /// Runs: away, home.
    pub runs: [u16; 2],
    pub innings: u8,
    /// Starting pitchers: away, home.
    pub starters: [PlayerId; 2],
    pub playoff: bool,
    pub digest: [u8; 32],
    pub log_bytes: u32,
}

/// One playoff series. `high` has home field.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlayoffSeries {
    pub name: String,
    pub high: TeamId,
    pub low: TeamId,
    pub best_of: u8,
    /// Wins: high, low.
    pub wins: [u8; 2],
    pub games: Vec<u32>,
}

impl PlayoffSeries {
    fn next_matchup(&self) -> (TeamId, TeamId) {
        if Self::high_hosts(self.wins[0] + self.wins[1]) { (self.high, self.low) } else { (self.low, self.high) }
    }

    fn need(&self) -> u8 {
        self.best_of / 2 + 1
    }
    pub fn over(&self) -> bool {
        self.wins[0] == self.need() || self.wins[1] == self.need()
    }
    pub fn winner(&self) -> Option<TeamId> {
        if self.wins[0] == self.need() {
            Some(self.high)
        } else if self.wins[1] == self.need() {
            Some(self.low)
        } else {
            None
        }
    }
    /// Does `high` host the series' game number `k` (from 0)? Home field is 2-2-1 in a best
    /// of five and 2-2-1-1-1 in a best of seven [E] (league-spec §2.4).
    pub fn high_hosts(k: u8) -> bool {
        matches!(k, 0 | 1 | 4 | 6)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Playoffs {
    /// Each league's seeds, best first.
    pub field: Vec<Vec<TeamId>>,
    /// Every series so far, in the order they were made.
    pub series: Vec<PlayoffSeries>,
    /// Index in `series` of the first series of the round being played.
    pub round_start: usize,
    /// 1 Division Series, 2 League Championship, 3 Championship.
    pub stage: u8,
    pub champion: Option<TeamId>,
}

/// The league in one season.
#[derive(Clone, Debug)]
pub struct League {
    pub offices: BTreeMap<TeamId, crate::offseason::Office>,
    pub seeds: Seeds,
    pub season: i32,
    pub teams: Vec<Team>,
    pub people: BTreeMap<PlayerId, Person>,
    /// Each club's players.
    pub clubs: Vec<Vec<PlayerId>>,
    pub free_agents: Vec<PlayerId>,
    pub schedule: Schedule,
    pub lineups: Vec<Lineup>,
    /// Each club's active 26 (league-spec §3.1); the rest of the club is its farm. Only the
    /// lineup and the rotation play until the game has substitutions.
    pub active: Vec<Vec<PlayerId>>,
    /// How many games each club has started: its place in the rotation's turn.
    pub turn: Vec<u32>,
    /// The last league day played (0 before opening day; playoff days continue the count).
    pub day: u16,
    pub games: Vec<GameRecord>,
    pub records: Vec<ClubRecord>,
    /// `wins[club][opponent]` in the regular season.
    pub wins: Vec<Vec<u16>>,
    pub stats: Stats,
    pub post: Stats,
    /// The statistics engine's books (docs/stats-engine-spec.md): full lines and splits.
    pub book: crate::statbook::StatBook,
    pub playoffs: Option<Playoffs>,
    /// The logs of the games of the last day played (game id, log), for the save to take.
    /// Not part of the league's state.
    pub day_logs: Vec<(u32, Vec<u8>)>,
    /// The farm league (league-spec §3.2): each club's players off its active roster.
    pub farm: Farm,
    /// A player sent to the farm this season, and the first league day he may come back
    /// (league-spec §3.1 item 3).
    pub return_day: BTreeMap<PlayerId, u16>,
    /// A pool player who entered the pool during this season, after opening day: the league
    /// day he entered on. A pool player not listed has been unsigned the whole season, and
    /// retires this winter (league-spec §5.4); the list is empty again each season.
    pub pool_since: BTreeMap<PlayerId, u16>,
    /// The id the next new player gets. Ids are never used again.
    pub next_player_id: PlayerId,
    /// Games each club plays in a regular season (162, or fewer in a small league).
    pub games_each: u16,
    /// The finished seasons, oldest first.
    pub history: Vec<crate::offseason::SeasonSummary>,
    /// Contracts and dead money (league-spec §6), and the money rules they follow.
    pub books: crate::money::Books,
    pub money: crate::money::MoneyConfig,
    /// Each club's general manager (league-spec §7.3).
    pub gms: Vec<crate::gm::Gm>,
    /// Each club's field manager (league-spec §7.3 item 5). Empty when a day from before there
    /// were any is built again: both sides then use the common calls.
    pub managers: Vec<bb_game::style::Style>,
    /// Do the computer clubs give regulars days off ([`crate::rest`])? `false` only while a day
    /// from before they did is built again ([`crate::save::Save::restore_played`]).
    pub days_off: bool,
    /// How players develop, and how far the clubs differ in it (#966). A league from before
    /// that has clubs that are all alike ([`DevConfig::club_spread`] 0).
    pub dev: DevConfig,
    /// Who they are, and the managers with no club. A club's manager has its style of `managers`.
    pub skippers: crate::skipper::Skippers,
    /// The rookies whose clocks started on the last day played, for the save to take. Not
    /// part of the league's state.
    pub debuts: Vec<PlayerId>,
    /// The general managers' and the trade rules' numbers.
    pub gm_cfg: crate::gm::GmConfig,
    pub trade_cfg: crate::trade::TradeConfig,
    /// The trades of this season, in order; and those made since the last day was saved
    /// (for the save to take; not part of the league's state).
    pub trades: Vec<crate::trade::TradeRecord>,
    pub day_trades: Vec<crate::trade::TradeRecord>,
    /// The trades that other clubs offered to `my_club` this season, in order.
    pub offers: Vec<crate::trade::OfferToMe>,
    /// The call-ups of this season, in order.
    pub moves: Vec<crate::moves::Move>,
    /// Who signed, was released, kept, let go or drafted in the winter before this season and
    /// since, in order.
    pub ledger: Vec<crate::ledger::Entry>,
    /// The club that a person runs: the computer does not make its call-ups. A save keeps it
    /// ([`crate::save::Save::my_club`]).
    pub my_club: Option<TeamId>,
    /// The scouting fog (league-spec §8): its numbers (`on`: the league option of item 7),
    /// and each player's playing time before this season, in thousandths of a full season.
    pub fog: crate::scout::FogConfig,
    pub exposure: BTreeMap<PlayerId, crate::scout::Exposure>,
    /// Awards and history (league-spec §2.4 item 3; `honors`): each player's finished
    /// big-league seasons, the awards of every season, the Hall of Fame, and the players
    /// who left the league (their names stay for the history pages).
    pub career: BTreeMap<PlayerId, Vec<crate::honors::SeasonLine>>,
    /// How each player changed in the last offseason (league-spec §5.2); empty before the
    /// first one.
    pub development: BTreeMap<PlayerId, crate::develop::Growth>,
    pub awards: Vec<crate::honors::Award>,
    pub hall: Vec<crate::honors::HallMember>,
    pub alumni: BTreeMap<PlayerId, crate::honors::Alumnus>,
    /// The awards' numbers.
    pub honor_cfg: crate::honors::HonorConfig,
    /// Each pitcher's outings this season, by day then game, at both levels (league-spec
    /// §3.3: one load record across levels). Derived from the games' logs; a new season
    /// starts rested.
    pub arms: BTreeMap<PlayerId, Vec<Outing>>,
}

/// A game to play.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Job {
    game_id: u32,
    day: u16,
    home: TeamId,
    away: TeamId,
    starters: [PlayerId; 2],
    playoff: bool,
}

/// A played game with its lines, before the merge.
struct Played {
    record: GameRecord,
    log: Vec<u8>,
    /// False: the game stopped at the game's inning budget with no winner.
    complete: bool,
}

/// Why a league day could not be played. The league is as it was before the day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DayError {
    /// This game did not end inside the game's inning budget (`bb_game`'s `MAX_INNINGS`, an
    /// operational limit and not a baseball rule), or ended level. It has no winner, so no
    /// result of the day went into the books.
    Incomplete { game_id: u32 },
    /// The playoffs have more games than there are playoff game ids (league-spec §4.5).
    TooManyGames,
    /// The game a person managed did not play out again as he saw it, or it is not a game of
    /// this day (league-spec §9.7).
    NotAsManaged { game_id: u32 },
}

/// A game of the next day that a person managed (league-spec §9.7). The day plays it again from
/// its first pitch, so its result comes from the day's own state like every other game's.
#[derive(Clone, Copy)]
pub struct Managed<'a> {
    pub game_id: u32,
    /// Play the game from its start to its end with his orders. `false`: it is not his game.
    pub play: &'a (dyn Fn(&mut bb_game::game::Game) -> bool + Sync),
}

/// A club's next game, ready for its first pitch ([`League::next_game_of`]).
pub struct NextGame {
    /// The league on that morning: a week's trades between computer clubs come before the games.
    pub league: League,
    pub game: bb_game::game::Game,
    pub game_id: u32,
    pub day: u16,
    pub away: TeamId,
    pub home: TeamId,
    pub playoff: bool,
}

/// The series still open, by index, and the next game of each.
type PlayoffMorning = (Vec<usize>, Vec<Job>);

/// The largest league the club list has names for.
pub const MOST_CLUBS: u16 = 30;

/// Fewest league days from one start to the next for a starting pitcher (three days' rest).
/// A club's rotation order can change in a season (a trade, a call-up, a re-ranking); the
/// pitcher in turn is skipped if he has pitched inside this gap.
pub const MIN_STARTER_GAP: u16 = 4;

/// The batting, pitching and fielding lines of one game, read from its log (D9).
/// `starters` and `runs` are away, home.
/// Every pitcher of both sides has his own line (the box score's, with its win and loss); a
/// level `runs` gives no decision.
pub type Lines = (Vec<(PlayerId, BatStat)>, Vec<(PlayerId, PitchStat)>, Vec<(PlayerId, u8, FieldStat)>);

/// Version byte for a stored `cache_game_derived` row.
const DERIVED_ROW_VERSION: u8 = 2;

/// Per-game derived facts not held in `cache_stat_*`: weather, pitcher outings for arm-load
/// tracking, and award-style fielding lines (`honors::fielding_from_log`).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct DerivedGame {
    pub weather: Option<bb_stats::GameWeather>,
    /// Pitcher outings in log order: `(player_id, effort, pitches)`.
    pub outings: Vec<(PlayerId, f64, u16)>,
    /// Fielding lines from `honors::fielding_from_log`.
    pub fielding: Vec<(PlayerId, u8, FieldStat)>,
}

impl DerivedGame {
    pub(crate) fn extract(
        log: &[u8],
        arm_speed: impl Fn(PlayerId) -> f64,
    ) -> Result<Self, bb_schema::log::LogError> {
        let header = bb_schema::log::read(log)?.header;
        let weather = bb_stats::GameWeather::read(header);
        Self::extract_with_weather(log, weather, arm_speed)
    }

    fn extract_with_weather(
        log: &[u8],
        weather: Option<bb_stats::GameWeather>,
        arm_speed: impl Fn(PlayerId) -> f64,
    ) -> Result<Self, bb_schema::log::LogError> {
        let mut outings = Vec::with_capacity(12);
        for side in bb_stats::pitcher_releases(log)? {
            for (id, speeds) in side {
                let v_max = arm_speed(id);
                let effort = speeds
                    .iter()
                    .map(|v| bb_agents::fatigue::effort(*v, v_max))
                    .sum::<f64>();
                let pitches = speeds.len().min(u16::MAX as usize) as u16;
                outings.push((id, effort, pitches));
            }
        }
        let fielding = crate::honors::fielding_from_log(log)?;
        Ok(Self {
            weather,
            outings,
            fielding,
        })
    }

    pub(crate) fn encode(&self) -> Vec<u8> {
        let mut e = Enc::new();
        e.u8(DERIVED_ROW_VERSION);
        match self.weather {
            None => e.u8(0),
            Some(w) => {
                e.u8(1);
                match w.park_index {
                    None => e.u8(0),
                    Some(idx) => {
                        e.u8(1);
                        e.u16(idx);
                    }
                }
                e.u8(w.wind_mph);
                e.u16(w.toward_deg);
                e.u16(w.temp_f as u16);
                e.u8(w.humidity_pct);
                e.u16(w.elevation_ft as u16);
                e.u8(w.rain as u8);
                e.u32(w.density_mg_m3);
                e.u16(w.first_pitch_min);
                e.u16(w.league_day);
                e.u8(w.sunny as u8);
            }
        }
        e.u32(self.outings.len() as u32);
        for &(id, effort, pitches) in &self.outings {
            e.u32(id);
            e.f64(effort);
            e.u16(pitches);
        }
        e.u32(self.fielding.len() as u32);
        for &(id, pos, f) in &self.fielding {
            e.u32(id);
            e.u8(pos);
            e.u32(f.g);
            e.u32(f.chances);
            e.u32(f.plays);
        }
        e.0
    }

    pub(crate) fn decode(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut d = Dec::new(bytes);
        // Version 1 had no first pitch, day or sun.
        let version = d.u8()?;
        if !(1..=DERIVED_ROW_VERSION).contains(&version) {
            return Err(DecodeError("a derived game row has an unknown version"));
        }
        let weather = match d.u8()? {
            0 => None,
            1 => {
                let park_index = match d.u8()? {
                    0 => None,
                    1 => Some(d.u16()?),
                    _ => return Err(DecodeError("invalid park flag")),
                };
                let wind_mph = d.u8()?;
                let toward_deg = d.u16()?;
                let temp_f = d.u16()? as i16;
                let humidity_pct = d.u8()?;
                let elevation_ft = d.u16()? as i16;
                let rain = match d.u8()? {
                    0 => false,
                    1 => true,
                    _ => return Err(DecodeError("invalid rain flag")),
                };
                let density_mg_m3 = d.u32()?;
                let (first_pitch_min, league_day, sunny) = match version {
                    1 => (0, 0, false),
                    _ => (
                        d.u16()?,
                        d.u16()?,
                        match d.u8()? {
                            0 => false,
                            1 => true,
                            _ => return Err(DecodeError("invalid sun flag")),
                        },
                    ),
                };
                Some(bb_stats::GameWeather {
                    park_index,
                    wind_mph,
                    toward_deg,
                    temp_f,
                    humidity_pct,
                    elevation_ft,
                    rain,
                    first_pitch_min,
                    league_day,
                    sunny,
                    density_mg_m3,
                })
            }
            _ => return Err(DecodeError("invalid weather flag")),
        };
        let n_out = d.u32()? as usize;
        let mut outings = Vec::with_capacity(n_out.min(64));
        for _ in 0..n_out {
            let id = d.u32()?;
            let effort = d.f64()?;
            let pitches = d.u16()?;
            outings.push((id, effort, pitches));
        }
        let n_fld = d.u32()? as usize;
        let mut fielding = Vec::with_capacity(n_fld.min(64));
        for _ in 0..n_fld {
            let id = d.u32()?;
            let pos = d.u8()?;
            let f = FieldStat {
                g: d.u32()?,
                chances: d.u32()?,
                plays: d.u32()?,
            };
            fielding.push((id, pos, f));
        }
        d.done()?;
        Ok(Self {
            weather,
            outings,
            fielding,
        })
    }
}

/// Everything parsed from one game's log, ready to merge into `League` in deterministic order.
pub(crate) struct ExtractedGame {
    pub record: GameRecord,
    pub book: bb_stats::game::GameBook,
    pub derived: DerivedGame,
    pub bat: Vec<(PlayerId, BatStat)>,
    pub pit: Vec<(PlayerId, PitchStat)>,
}

fn bat_stat_from(b: &bb_stats::line::BatLine) -> BatStat {
    BatStat {
        g: b.g,
        pa: b.pa,
        ab: b.ab,
        h: b.h,
        doubles: b.d2,
        triples: b.d3,
        hr: b.hr,
        runs: b.r,
        rbi: b.rbi,
        bb: b.bb,
        k: b.k,
        hbp: b.hbp,
        sf: b.sf,
    }
}

fn pitch_stat_from(p: &bb_stats::line::PitLine) -> PitchStat {
    PitchStat {
        g: p.g,
        w: p.w,
        l: p.l,
        outs: p.outs,
        bf: p.bf,
        h: p.h,
        runs: p.r,
        bb: p.bb,
        k: p.k,
        hr: p.hr,
        hbp: p.hbp,
        pitches: p.pitches,
    }
}

/// Parse one game's log into `GameBook`, `DerivedGame`, and batting/pitching lines.
/// Pure and thread-safe so cache-miss replays can run across cores.
pub(crate) fn extract_game(
    mut g: GameRecord,
    log: &[u8],
    arm_speed: impl Fn(PlayerId) -> f64,
) -> Result<ExtractedGame, bb_schema::log::LogError> {
    let book = bb_stats::game::game_book(log)?;
    let derived = DerivedGame::extract_with_weather(log, book.weather, arm_speed)?;
    g.weather = derived.weather;
    let book_runs = [book.sides[0].runs as u16, book.sides[1].runs as u16];
    let pitchers_identified = book
        .sides
        .iter()
        .all(|s| s.pitchers.iter().all(|p| p.who.player_id != 0));
    let (bat, pit) = if g.runs[0] != g.runs[1] && book_runs == g.runs && pitchers_identified {
        let mut bat = Vec::with_capacity(18);
        let mut pit = Vec::with_capacity(8);
        for side in &book.sides {
            for b in &side.batters {
                bat.push((b.who.player_id, bat_stat_from(&b.lines[0])));
            }
            for p in &side.pitchers {
                pit.push((p.who.player_id, pitch_stat_from(&p.lines[0])));
            }
        }
        (bat, pit)
    } else {
        let ((bat, pit, _), weather) = lines_and_weather(log, g.starters, g.runs)?;
        g.weather = weather;
        (bat, pit)
    };
    Ok(ExtractedGame {
        record: g,
        book,
        derived,
        bat,
        pit,
    })
}

pub fn lines_from_log(log: &[u8], starters: [PlayerId; 2], runs: [u16; 2]) -> Result<Lines, bb_schema::log::LogError> {
    lines_and_weather(log, starters, runs).map(|(lines, _)| lines)
}

fn lines_and_weather(log: &[u8], starters: [PlayerId; 2], runs: [u16; 2]) -> Result<(Lines, Option<bb_stats::GameWeather>), bb_schema::log::LogError> {
    let b = bb_stats::box_score(log)?;
    let mut bat = Vec::with_capacity(18);
    for side in 0..2 {
        for l in &b.batting[side] {
            bat.push((l.player_id, BatStat { g: 1, pa: l.pa, ab: l.ab, h: l.h, doubles: l.doubles, triples: l.triples, hr: l.hr, runs: l.runs, rbi: l.rbi, bb: l.bb, k: l.k, hbp: l.hbp, sf: l.sf }));
        }
    }
    // A level score has no winner and no loser (such a game is never merged: `DayError`).
    // The decisions are the scorer's (OBR 9.17); if `runs` names the other winner than the
    // log, each side's starter takes his side's result.
    let level = runs[0] == runs[1];
    let agree = b.final_score.is_some_and(|(a, h)| (a > h) == (runs[0] > runs[1]));
    let mut pit = Vec::with_capacity(8);
    for side in 0..2 {
        let (won, lost) = (runs[side] > runs[1 - side], runs[side] < runs[1 - side]);
        for (i, p) in b.pitching[side].iter().enumerate() {
            let (w, l) = if level {
                (false, false)
            } else if agree {
                (p.decision == 'W', p.decision == 'L')
            } else {
                (won && i == 0, lost && i == 0)
            };
            let id = if p.player_id != 0 { p.player_id } else { starters[side] };
            pit.push((id, PitchStat { g: 1, w: w as u32, l: l as u32, outs: p.outs, bf: p.bf, h: p.h, runs: p.r, bb: p.bb, k: p.k, hr: p.hr, hbp: p.hbp, pitches: p.pitches }));
        }
    }
    Ok(((bat, pit, crate::honors::fielding_from_log(log)?), b.weather))
}

/// Has a starter had his days off by league day `day`?
fn rested(arms: &BTreeMap<PlayerId, Vec<Outing>>, id: PlayerId, day: u16) -> bool {
    arms.get(&id)
        .and_then(|o| o.iter().map(|o| o.day).max())
        .is_none_or(|last| day.saturating_sub(last) >= MIN_STARTER_GAP)
}

impl League {
    /// Each player's playing time in this season so far, at each level (league-spec §8 item
    /// 2): his plate appearances or outs against a full season's.
    pub fn played(&self) -> BTreeMap<PlayerId, crate::scout::Exposure> {
        let teams = self.teams.len().max(1);
        let farm_games = (2 * self.farm.schedule.games.len() / teams) as u32;
        let mut out: BTreeMap<PlayerId, crate::scout::Exposure> = BTreeMap::new();
        for (stats, games, big) in [(&self.stats, self.games_each as u32, true), (&self.farm.stats, farm_games, false)] {
            let ids: std::collections::BTreeSet<PlayerId> = stats.bat.keys().chain(stats.pit.keys()).copied().collect();
            for id in ids {
                let share = self.fog.share(stats.bat.get(&id).map_or(0, |b| b.pa), stats.pit.get(&id).map_or(0, |p| p.outs), games);
                let e = out.entry(id).or_default();
                if big { e.big = share } else { e.farm = share }
            }
        }
        out
    }

    /// The clubs' scouting at this moment (league-spec §8). The general managers see the
    /// players only through it.
    pub fn lens(&self) -> crate::scout::Lens<'_> {
        let mut exposure = self.exposure.clone();
        for (id, e) in self.played() {
            let x = exposure.entry(id).or_default();
            *x = x.plus(e);
        }
        crate::scout::Lens::new(&self.people, &self.clubs, exposure, self.seeds.stream(), self.fog, self.season)
    }

    /// The trading floor with the truth in place of the scouting reports: the measure of
    /// who won a trade (league-spec §7.6 item 2). No general manager gets it.
    pub fn true_floor(&self) -> crate::trade::Floor<'_> {
        self.floor_with(crate::scout::Lens::truth(&self.people, self.season))
    }

    /// A new league in its first season: the startup history and draft, automatic lineups
    /// and the schedule. Thirty clubs play the 162-game schedule; another (even) number plays
    /// `games` games each as a small test league (league-spec §2.1 item 1).
    pub fn new(league_seed: u64, clubs: u16, games: u16) -> Result<League, ScheduleError> {
        Self::with_fog(league_seed, clubs, games, crate::scout::FogConfig::default())
    }

    /// A new league with the fog's numbers given (league-spec §8 item 7: the fog off is a
    /// league option, set when the league is made).
    pub fn with_fog(
        league_seed: u64,
        clubs: u16,
        games: u16,
        fog: crate::scout::FogConfig,
    ) -> Result<League, ScheduleError> {
        Self::with_startup(
            league_seed,
            clubs,
            games,
            fog,
            &BootConfig::for_teams(clubs),
            &ValueModel::first(),
        )
    }

    /// A new league with the numbers of its startup history given too, and the Value model that
    /// its startup history, draft and first lineups go by.
    pub fn with_startup(
        league_seed: u64,
        clubs: u16,
        games: u16,
        fog: crate::scout::FogConfig,
        boot: &BootConfig,
        model: &ValueModel,
    ) -> Result<League, ScheduleError> {
        // The club list has 30 names, and a season's games must fit the game ids of one level.
        if clubs > MOST_CLUBS {
            return Err(ScheduleError::TooManyClubs { most: MOST_CLUBS });
        }
        if clubs as u32 * games as u32 / 2 > REGULAR_N_MAX {
            return Err(ScheduleError::TooManyGames { games: clubs as u32 * games as u32 / 2, most: REGULAR_N_MAX });
        }
        let seeds = Seeds::new(league_seed);
        let season = 1;
        let (teams, schedule) = if clubs == 30 && games == 162 {
            let t = default_teams();
            let s = full_season(&t, &seeds, season)?;
            (t, s)
        } else {
            (small_teams(clubs), small_season(clubs, games, &seeds, season)?)
        };
        let s = startup_with_fog(
            &seeds,
            clubs,
            season,
            boot,
            &GenConfig::default(),
            &DevConfig::default(),
            model,
            fog,
        );
        let club_ids: Vec<Vec<PlayerId>> = s
            .clubs
            .iter()
            .map(|c| c.iter().map(|p| p.player).collect())
            .collect();
        // Before opening-day active rosters exist, each club scouts its drafted players with
        // pre-club exposure (one farm season per year since draft class) and 40% own sharpness.
        let pre_exposure = crate::scout::startup_exposure(&s.people, &[], season);
        let pre_lens = crate::scout::Lens::new(
            &s.people,
            &club_ids,
            pre_exposure,
            seeds.stream(),
            fog,
            season,
        );
        let pre_lineups: Vec<Lineup> = club_ids
            .iter()
            .enumerate()
            .map(|(t, c)| {
                auto_lineup_seen(&pre_lens, t as TeamId, c, model)
                    .expect("a startup club has a lineup")
            })
            .collect();
        let active: Vec<Vec<PlayerId>> = club_ids
            .iter()
            .zip(&pre_lineups)
            .enumerate()
            .map(|(t, (c, l))| auto_active_seen(&pre_lens, t as TeamId, c, l, model, season))
            .collect();
        let n = clubs as usize;
        let exposure = crate::scout::startup_exposure(&s.people, &active, season);
        // Set opening-day big-league and farm lineups from the same lens `League::lens()` exposes
        // on day 0, so later split re-rankings without splits never reshuffle the starting order.
        let opening_lens = crate::scout::Lens::new(
            &s.people,
            &club_ids,
            exposure.clone(),
            seeds.stream(),
            fog,
            season,
        );
        let lineups: Vec<Lineup> = active
            .iter()
            .enumerate()
            .map(|(t, a)| {
                auto_lineup_seen(&opening_lens, t as TeamId, a, model)
                    .expect("an active roster has a lineup")
            })
            .collect();
        let farm = Farm::new(
            &seeds,
            season,
            schedule.days,
            crate::farm::farm_lineups_seen(&opening_lens, &club_ids, &active, model)
                .expect("a startup club has a farm side"),
        )?;
        let money = crate::money::MoneyConfig::default();
        let books = match s.books {
            Some(books) => books,
            None => crate::money::startup_books(
                &seeds,
                &opening_lens,
                &club_ids,
                &active,
                season,
                model,
                &money,
            ),
        };
        let gms = crate::gm::personalities(seeds.stream(), clubs)
            .into_iter()
            .map(|personality| crate::gm::Gm {
                personality,
                mode: crate::gm::Mode::Balanced,
            })
            .collect();
        let managers = crate::gm::managers(seeds.stream(), clubs);
        Ok(League {
            offices: BTreeMap::new(),
            fog,
            exposure,
            books,
            money,
            gms,
            skippers: crate::skipper::Skippers::new(seeds.stream(), &managers, season),
            managers,
            days_off: true,
            dev: DevConfig::default(),
            debuts: Vec::new(),
            gm_cfg: crate::gm::GmConfig::default(),
            trade_cfg: crate::trade::TradeConfig::default(),
            trades: Vec::new(),
            day_trades: Vec::new(),
            offers: Vec::new(),
            moves: Vec::new(),
            ledger: Vec::new(),
            my_club: None,
            farm,
            return_day: BTreeMap::new(),
            pool_since: BTreeMap::new(),
            seeds,
            season,
            teams,
            people: s.people,
            clubs: club_ids,
            free_agents: s.free_agents,
            schedule,
            lineups,
            active,
            turn: vec![0; n],
            day: 0,
            games: Vec::new(),
            records: vec![ClubRecord::default(); n],
            wins: vec![vec![0; n]; n],
            stats: Stats::default(),
            post: Stats::default(),
            book: Default::default(),
            playoffs: None,
            day_logs: Vec::new(),
            next_player_id: s.next_player_id,
            games_each: games,
            history: Vec::new(),
            career: BTreeMap::new(),
            development: BTreeMap::new(),
            awards: Vec::new(),
            hall: Vec::new(),
            alumni: BTreeMap::new(),
            honor_cfg: crate::honors::HonorConfig::default(),
            arms: BTreeMap::new(),
        })
    }

    /// How well each club teaches its young players now, from -2 to 2 ([`crate::develop`]). The
    /// owner's club is average (0).
    pub fn teaching(&self) -> Vec<i32> {
        let teams = self.teams.len() as u16;
        let clubs = crate::develop::teaching(self.seeds.stream(), teams);
        let dev = DevConfig {
            my_club: self.my_club,
            ..self.dev
        };
        (0..teams).map(|t| dev.level(&clubs, t)).collect()
    }

    pub fn regular_season_over(&self) -> bool {
        self.day >= self.schedule.days
    }

    /// A pitcher's load on the morning of league day `day` (league-spec §3.3): the effort of
    /// his outings this season less each night's recovery (his `Recovery`), his pitches on
    /// each of the last days and the days in a row he pitched.
    pub fn arm_load(&self, id: PlayerId, day: u16) -> bb_agents::fatigue::ArmLoad {
        use bb_agents::fatigue::{ArmLoad, LOAD_DAYS, recovery_for_grade};
        let mut load = ArmLoad::default();
        let Some(outings) = self.arms.get(&id) else { return load };
        let recovery = self.people.get(&id).map_or(bb_agents::fatigue::RECOVERY_PER_DAY, |p| recovery_for_grade(p.attrs.grade(crate::attr::Attr::Recovery, p.player.role)));
        let mut last: Option<u16> = None;
        for o in outings.iter().filter(|o| o.day < day) {
            if let Some(d) = last.filter(|d| *d < o.day) {
                load.residual = (load.residual - recovery * (o.day - d) as f64).max(0.0);
            }
            load.residual += o.effort;
            load.total_effort += o.effort;
            last = Some(o.day);
            let ago = (day - o.day) as usize;
            if (1..=LOAD_DAYS).contains(&ago) {
                load.pitches[ago - 1] = load.pitches[ago - 1].saturating_add(o.pitches);
            }
        }
        if let Some(d) = last {
            load.residual = (load.residual - recovery * (day - d) as f64).max(0.0);
        }
        let days: std::collections::BTreeSet<u16> = outings.iter().filter(|o| o.day < day).map(|o| o.day).collect();
        load.days_in_row = (1..=day).take_while(|k| days.contains(&(day - k))).count().min(u8::MAX as usize) as u8;
        load
    }

    /// May this pitcher start on league day `day`, or has he pitched too recently?
    pub fn rested(&self, id: PlayerId, day: u16) -> bool {
        rested(&self.arms, id, day)
    }

    /// The players a club has at this level today: its active 26, or the rest of the club on
    /// the farm.
    fn level_players(&self, club: usize, farm: bool) -> Vec<PlayerId> {
        if farm { self.clubs[club].iter().copied().filter(|id| !self.active[club].contains(id)).collect() } else { self.active[club].clone() }
    }

    /// The game's two sides as the game takes them: away, home. Each brings its bench and
    /// bullpen from the players at its level, every pitcher with his load this morning.
    fn spec(&self, j: &Job) -> GameSpec {
        let farm = is_farm(j.game_id);
        let side = |club: TeamId, i: usize| {
            let starter = j.starters[i];
            let facing = self.people[&j.starters[1 - i]].player.throws;
            let name = self.teams[club as usize].name();
            let players = self.level_players(club as usize, farm);
            let load = |id: PlayerId| self.arm_load(id, j.day);
            if farm {
                self.farm.lineups[club as usize].team_spec_full(&format!("{name} farm"), &self.people, starter, facing, &players, &load)
            } else {
                // Days off are for the games of the schedule: not for a practice game or the playoffs.
                let practice = crate::schedule::game_n(j.game_id) == crate::schedule::PRACTICE_N;
                let scheduled = !j.playoff && !practice;
                let line = if scheduled {
                    self.orders_today(club, j.day)
                } else {
                    self.lineups[club as usize].clone()
                };
                bb_game::spec::TeamSpec {
                    manager: self.managers.get(club as usize).copied(),
                    ..line.team_spec_full(&name, &self.people, starter, facing, &players, &load)
                }
            }
        };
        GameSpec { teams: [side(j.away, 0), side(j.home, 1)], game_id: j.game_id }
    }

    /// Recreate the game immediately after its day commits, before any further
    /// roster changes. Arm loads exclude today's outings, and starters come
    /// from the final (including any rest skips and morning transactions).
    pub fn replay_today(&self, club: TeamId) -> Option<bb_game::game::Game> {
        let g = self.games.iter().find(|g| g.day == self.day && (g.home == club || g.away == club))?;
        let job = Job { game_id: g.game_id, day: g.day, home: g.home, away: g.away, starters: g.starters, playoff: g.playoff };
        let weather = g
            .weather
            .map(|w| Conditions {
                wind_mph: w.wind_mph,
                toward_deg: w.toward_deg,
                temp_f: w.temp_f,
                elevation_ft: w.elevation_ft,
                humidity_pct: w.humidity_pct,
                rain: w.rain,
                first_pitch_min: w.first_pitch_min,
                league_day: w.league_day,
                sunny: w.sunny,
            })
            .unwrap_or_default();
        // A saved game without a named park used the original reference field
        // and hop detection, even if its local weather was at altitude.
        let seed = self.seeds.game(self.season as u32, g.game_id);
        let spec = self.spec(&job);
        match g.weather.and_then(|w| w.park_index) {
            Some(index) => bb_game::game::Game::from_spec_park(seed, true, &spec, weather, index),
            None => bb_game::game::Game::from_legacy_league(seed, true, &spec, weather),
        }
        .ok()
    }

    /// `record` keeps what a viewer draws. The game is the same without.
    fn home_game(&self, j: &Job, record: bool) -> bb_game::game::Game {
        let weather = Conditions::seeded(self.seeds.season(self.season as u32), j.home, j.day);
        bb_game::game::Game::from_spec_park(
            self.seeds.game(self.season as u32, j.game_id),
            record,
            &self.spec(j),
            weather,
            j.home,
        )
        .expect("an automatic lineup is legal")
    }

    fn play_one(&self, j: &Job, managed: Option<Managed>) -> Result<Played, DayError> {
        let mut game = self.home_game(j, false);
        match managed.filter(|m| m.game_id == j.game_id) {
            Some(m) if !(m.play)(&mut game) => {
                return Err(DayError::NotAsManaged { game_id: j.game_id });
            }
            Some(_) => {}
            None => while game.step_pitch().is_some() {},
        }
        let r = game.finish();
        Ok(Played {
            complete: r.complete && r.runs[0] != r.runs[1],
            record: GameRecord {
                weather: None,
                game_id: j.game_id,
                day: j.day,
                home: j.home,
                away: j.away,
                runs: r.runs,
                innings: r.innings,
                starters: j.starters,
                playoff: j.playoff,
                digest: r.digest,
                log_bytes: r.log.len() as u32,
            },
            log: r.log,
        })
    }

    /// A practice game between two clubs as they are this morning: the next league day's
    /// starters, arm loads and weather in the home club's park. It only reads the league, so
    /// nothing from it counts. `record` keeps what a viewer draws. The game is the same without.
    /// `None` unless both clubs play here and they differ.
    pub fn practice_game(
        &self,
        away: TeamId,
        home: TeamId,
        seed: u64,
        record: bool,
    ) -> Option<bb_game::game::Game> {
        if away == home
            || [away, home]
                .iter()
                .any(|c| !self.teams.iter().any(|t| t.id == *c))
        {
            return None;
        }
        let day = self.next_day();
        let starters = [away, home].map(|c| {
            self.lineups[c as usize]
                .starter_rested(self.turn[c as usize] as usize, |id| self.rested(id, day))
        });
        let job = Job {
            game_id: crate::schedule::game_id(self.season, crate::schedule::PRACTICE_N),
            day,
            home,
            away,
            starters,
            playoff: false,
        };
        let weather = Conditions::seeded(self.seeds.season(self.season as u32), home, day);
        bb_game::game::Game::from_spec_park(seed, record, &self.spec(&job), weather, home).ok()
    }

    /// A job for each of these games (away, home), with each club's next starter.
    fn jobs(&mut self, day: u16, games: &[(u32, TeamId, TeamId)], playoff: bool) -> Vec<Job> {
        games
            .iter()
            .map(|(game_id, away, home)| {
                let (lineups, turn) = if is_farm(*game_id) { (&self.farm.lineups, &mut self.farm.turn) } else { (&self.lineups, &mut self.turn) };
                let arms = &self.arms;
                let starters = [*away, *home].map(|c| {
                    let s = lineups[c as usize]
                        .starter_rested(turn[c as usize] as usize, |id| rested(arms, id, day));
                    turn[c as usize] += 1;
                    s
                });
                Job { game_id: *game_id, day, home: *home, away: *away, starters, playoff }
            })
            .collect()
    }

    /// Put one played game in the books: records, head-to-head wins, season lines.
    pub fn merge(&mut self, g: GameRecord, log: &[u8]) -> Result<(), bb_schema::log::LogError> {
        let people = &self.people;
        let extracted = extract_game(g, log, |id| {
            people
                .get(&id)
                .map_or(0.0, |p| p.attrs.get(crate::attr::Attr::ArmSpeed))
        })?;
        self.merge_extracted(extracted);
        Ok(())
    }

    /// Merge an already-parsed game into the league's books, records, outings and season lines.
    pub(crate) fn merge_extracted(&mut self, ex: ExtractedGame) {
        let g = ex.record;
        for &(id, effort, pitches) in &ex.derived.outings {
            let o = Outing {
                day: g.day,
                game_id: g.game_id,
                effort,
                pitches,
            };
            let list = self.arms.entry(id).or_default();
            let at = list.partition_point(|x| (x.day, x.game_id) < (o.day, o.game_id));
            list.insert(at, o);
        }
        self.book.merge_book(&g, &ex.book);
        let (a, h) = (g.away as usize, g.home as usize);
        let home_won = g.runs[1] > g.runs[0];
        if is_farm(g.game_id) {
            // The farm league's own books (league-spec §3.2 item 1).
            for (club, rs, ra, won, at_home) in [
                (a, g.runs[0], g.runs[1], !home_won, false),
                (h, g.runs[1], g.runs[0], home_won, true),
            ] {
                let r = &mut self.farm.records[club];
                r.rs += rs as u32;
                r.ra += ra as u32;
                r.w += won as u32;
                r.l += !won as u32;
                r.home_w += (at_home && won) as u32;
                r.home_l += (at_home && !won) as u32;
            }
            for (id, line) in &ex.bat {
                self.farm.stats.bat.entry(*id).or_default().add(line);
            }
            for (id, line) in &ex.pit {
                self.farm.stats.pit.entry(*id).or_default().add(line);
            }
            for (id, position, line) in &ex.derived.fielding {
                self.farm.stats.add_fielding(*id, *position, line);
            }
            self.farm.games.push(g);
            return;
        }
        if !g.playoff {
            for (club, rs, ra, won, at_home) in [
                (a, g.runs[0], g.runs[1], !home_won, false),
                (h, g.runs[1], g.runs[0], home_won, true),
            ] {
                let r = &mut self.records[club];
                r.rs += rs as u32;
                r.ra += ra as u32;
                r.w += won as u32;
                r.l += !won as u32;
                r.home_w += (at_home && won) as u32;
                r.home_l += (at_home && !won) as u32;
            }
            if home_won {
                self.wins[h][a] += 1;
            } else {
                self.wins[a][h] += 1;
            }
        }
        let stats = if g.playoff { &mut self.post } else { &mut self.stats };
        for (id, line) in &ex.bat {
            stats.bat.entry(*id).or_default().add(line);
        }
        for (id, line) in &ex.pit {
            stats.pit.entry(*id).or_default().add(line);
        }
        for (id, position, line) in &ex.derived.fielding {
            stats.add_fielding(*id, *position, line);
        }
        self.games.push(g);
    }

    /// Reconstruct the current season's derived state directly from verified cache tables,
    /// avoiding decompressing and replaying every game log on open.
    pub(crate) fn apply_cached_season(
        &mut self,
        books: [crate::statbook::Book; 3],
        games: Vec<(GameRecord, DerivedGame)>,
    ) {
        fn fill_bat_pit(stats: &mut Stats, book: &crate::statbook::Book) {
            for (&(id, _), b) in &book.bat {
                stats.bat.entry(id).or_default().add(&bat_stat_from(b));
            }
            for (&(id, _), p) in &book.pit {
                stats.pit.entry(id).or_default().add(&pitch_stat_from(p));
            }
        }
        self.book.now = books;
        self.book.dirty.clear();
        fill_bat_pit(&mut self.stats, &self.book.now[crate::statbook::Level::Big as usize]);
        fill_bat_pit(&mut self.post, &self.book.now[crate::statbook::Level::Post as usize]);
        fill_bat_pit(
            &mut self.farm.stats,
            &self.book.now[crate::statbook::Level::Farm as usize],
        );
        for (mut g, derived) in games {
            g.weather = derived.weather;
            for (id, effort, pitches) in derived.outings {
                let o = Outing {
                    day: g.day,
                    game_id: g.game_id,
                    effort,
                    pitches,
                };
                let list = self.arms.entry(id).or_default();
                let at = list.partition_point(|x| (x.day, x.game_id) < (o.day, o.game_id));
                list.insert(at, o);
            }
            let (a, h) = (g.away as usize, g.home as usize);
            let home_won = g.runs[1] > g.runs[0];
            if is_farm(g.game_id) {
                for (club, rs, ra, won, at_home) in [
                    (a, g.runs[0], g.runs[1], !home_won, false),
                    (h, g.runs[1], g.runs[0], home_won, true),
                ] {
                    let r = &mut self.farm.records[club];
                    r.rs += rs as u32;
                    r.ra += ra as u32;
                    r.w += won as u32;
                    r.l += !won as u32;
                    r.home_w += (at_home && won) as u32;
                    r.home_l += (at_home && !won) as u32;
                }
                for (id, position, line) in &derived.fielding {
                    self.farm.stats.add_fielding(*id, *position, line);
                }
                self.farm.turn[h] += 1;
                self.farm.turn[a] += 1;
                self.farm.games.push(g);
            } else {
                if !g.playoff {
                    for (club, rs, ra, won, at_home) in [
                        (a, g.runs[0], g.runs[1], !home_won, false),
                        (h, g.runs[1], g.runs[0], home_won, true),
                    ] {
                        let r = &mut self.records[club];
                        r.rs += rs as u32;
                        r.ra += ra as u32;
                        r.w += won as u32;
                        r.l += !won as u32;
                        r.home_w += (at_home && won) as u32;
                        r.home_l += (at_home && !won) as u32;
                    }
                    if home_won {
                        self.wins[h][a] += 1;
                    } else {
                        self.wins[a][h] += 1;
                    }
                }
                let stats = if g.playoff { &mut self.post } else { &mut self.stats };
                for (id, position, line) in &derived.fielding {
                    stats.add_fielding(*id, *position, line);
                }
                self.turn[h] += 1;
                self.turn[a] += 1;
                self.games.push(g);
            }
        }
    }

    /// Play these games in parallel and merge them in order (the day barrier). A game with
    /// no winner stops the day before any result is merged.
    fn play(
        &mut self,
        jobs: &[Job],
        threads: usize,
        managed: Option<Managed>,
    ) -> Result<(), DayError> {
        if let Some(m) = managed.filter(|m| !jobs.iter().any(|j| j.game_id == m.game_id)) {
            return Err(DayError::NotAsManaged { game_id: m.game_id });
        }
        let played = par_map(jobs, threads, |j| self.play_one(j, managed));
        self.take_in(played.into_iter().collect::<Result<_, _>>()?)
    }

    /// Put the day's played games in the books, all of them or none.
    fn take_in(&mut self, played: Vec<Played>) -> Result<(), DayError> {
        if let Some(p) = played.iter().find(|p| !p.complete) {
            return Err(DayError::Incomplete { game_id: p.record.game_id });
        }
        self.day_logs.clear();
        for p in played {
            self.merge(p.record, &p.log).expect("a finished game has a readable log");
            self.day_logs.push((p.record.game_id, p.log));
        }
        Ok(())
    }

    /// Do one step on a copy and keep the copy only if the step worked: an error leaves the
    /// league as it was.
    fn whole<T>(&mut self, step: impl FnOnce(&mut League) -> Result<T, DayError>) -> Result<T, DayError> {
        // The last day's logs are not state: they are not copied.
        let logs = std::mem::take(&mut self.day_logs);
        let mut next = self.clone();
        match step(&mut next) {
            Ok(out) => {
                if next.day_logs.is_empty() {
                    next.day_logs = logs;
                }
                *self = next;
                Ok(out)
            }
            Err(e) => {
                self.day_logs = logs;
                Err(e)
            }
        }
    }

    /// Play the next league day of the regular season. `false`: the season is over.
    pub fn play_day(&mut self, threads: usize) -> Result<bool, DayError> {
        if self.regular_season_over() {
            return Ok(false);
        }
        self.whole(|l| l.regular_day(threads, None))
    }

    /// A rookie on the active 26 of a club that plays today has made his debut: his three
    /// contract years start with this season (league-spec §6.3 item 2). A club with no game
    /// (an off day, or out of the playoffs) debuts nobody, and the playoffs count.
    fn start_debut_clocks(&mut self, games: &[(u32, TeamId, TeamId)]) {
        self.debuts.clear();
        let playing: std::collections::BTreeSet<TeamId> = games.iter().filter(|g| !is_farm(g.0)).flat_map(|g| [g.1, g.2]).collect();
        for c in playing {
            for id in &self.active[c as usize] {
                if let Some(k) = self.books.contracts.get_mut(id).filter(|k| k.unclocked()) {
                    k.start_clock(self.season, &self.money);
                    self.debuts.push(*id);
                }
            }
        }
    }

    fn regular_day(&mut self, threads: usize, managed: Option<Managed>) -> Result<bool, DayError> {
        let jobs = self.regular_morning();
        self.play(&jobs, threads, managed)?;
        self.day += 1;
        Ok(true)
    }

    /// The week's end on which the general managers pick their modes again (§7.3 item 1). None:
    /// the season is too short for one before the deadline.
    pub fn plan_day(&self) -> Option<u16> {
        let (days, week) = (self.schedule.days, self.trade_cfg.week_days.max(1));
        let day = (f64::from(days) * self.gm_cfg.plan_share).ceil() as u16;
        let day = day.next_multiple_of(week);
        (day > 0 && day <= self.trade_cfg.deadline(days)).then_some(day)
    }

    /// Each general manager picks his mode from his club's record and roster (§7.3 item 1).
    pub(crate) fn pick_plans(&mut self) {
        let model = self.stat_model();
        let strength = {
            let lens = self.lens();
            let market =
                crate::money::Market::new(&lens, self.teams.len() as u16, &model, &self.money);
            crate::gm::strengths(&lens, &self.clubs, &market, &model)
        };
        let pct: Vec<f64> = self.records.iter().map(ClubRecord::pct).collect();
        let leagues: Vec<u8> = self.teams.iter().map(|t| t.league).collect();
        let share = f64::from(self.day) / f64::from(self.schedule.days.max(1));
        let modes = crate::gm::modes_in_season(&strength, &pct, share, &leagues, &self.gm_cfg);
        for (gm, mode) in self.gms.iter_mut().zip(modes) {
            gm.mode = mode;
        }
    }

    /// Everything of a regular-season day that comes before its games.
    pub(crate) fn regular_morning(&mut self) -> Vec<Job> {
        let day = self.day + 1;
        let new_week = self.day.is_multiple_of(self.trade_cfg.week_days.max(1));
        if new_week {
            // A month before the deadline each club looks at where it stands.
            if self.plan_day() == Some(self.day) {
                self.pick_plans();
            }
            // Once a week up to the deadline the CPU clubs trade (league-spec §7.4 item 6),
            // and all season they look at the free agents (§6.6 item 4).
            if self.trade_window_open() {
                self.cpu_trades();
            }
            self.cpu_signings();
        }
        self.cpu_moves();
        // The offer to the owner comes after every other move of the morning, so that it is still
        // as good when he reads it.
        if new_week && self.trade_window_open() {
            self.week_offer();
        }
        // The day's big-league games, then its farm games: one batch, merged in id order.
        let games: Vec<(u32, TeamId, TeamId)> = self.schedule.games_on(day).iter().chain(self.farm.schedule.games_on(day)).map(|g| (g.game_id, g.away, g.home)).collect();
        self.start_debut_clocks(&games);
        self.jobs(day, &games, false)
    }

    /// These clubs in standings order, best first (league-spec §2.4 item 2): by share of
    /// games won; clubs level on that by their games against each other, then by run
    /// difference, then by a keyed draw (`TieBreak`). No tiebreak games.
    pub fn standing_order(&self, clubs: &[TeamId]) -> Vec<TeamId> {
        let mut out = clubs.to_vec();
        // Exact comparison of won shares: w1 / g1 against w2 / g2.
        let share = |c: TeamId| {
            let r = &self.records[c as usize];
            (r.w as u64, (r.w + r.l).max(1) as u64)
        };
        out.sort_by(|x, y| {
            let ((wx, gx), (wy, gy)) = (share(*x), share(*y));
            (wy * gx).cmp(&(wx * gy)).then(x.cmp(y))
        });
        let level = |x: TeamId, y: TeamId| {
            let ((wx, gx), (wy, gy)) = (share(x), share(y));
            wx * gy == wy * gx
        };
        let mut i = 0;
        while i < out.len() {
            let mut k = i + 1;
            while k < out.len() && level(out[i], out[k]) {
                k += 1;
            }
            if k - i > 1 {
                let group: Vec<TeamId> = out[i..k].to_vec();
                let key = |c: TeamId| {
                    let (mut w, mut l) = (0u32, 0u32);
                    for o in group.iter().filter(|o| **o != c) {
                        w += self.wins[c as usize][*o as usize] as u32;
                        l += self.wins[*o as usize][c as usize] as u32;
                    }
                    let head = if w + l == 0 { 0.5 } else { w as f64 / (w + l) as f64 };
                    let r = &self.records[c as usize];
                    let draw = rng(self.seeds.stream(), Purpose::TieBreak, self.season as u32, c, 0).uniform();
                    (head, r.rs as i64 - r.ra as i64, draw)
                };
                out[i..k].sort_by(|x, y| {
                    let (a, b) = (key(*x), key(*y));
                    b.0.total_cmp(&a.0).then(b.1.cmp(&a.1)).then(a.2.total_cmp(&b.2))
                });
            }
            i = k;
        }
        out
    }

    /// The clubs of each division in standings order: (league, division, clubs).
    pub fn standings(&self) -> Vec<(u8, u8, Vec<TeamId>)> {
        let mut keys: Vec<(u8, u8)> = self.teams.iter().map(|t| (t.league, t.division)).collect();
        keys.sort_unstable();
        keys.dedup();
        keys.into_iter().map(|(l, d)| (l, d, self.standing_order(&self.teams.iter().filter(|t| t.league == l && t.division == d).map(|t| t.id).collect::<Vec<_>>()))).collect()
    }

    /// Each league's playoff field, best seed first (league-spec §2.4 item 1, L4). A league
    /// of three divisions: the division winners by record, then the best other club. Any
    /// other league: its best four clubs (its best two if it has fewer than four).
    pub fn playoff_field(&self) -> Vec<Vec<TeamId>> {
        let mut leagues: Vec<u8> = self.teams.iter().map(|t| t.league).collect();
        leagues.sort_unstable();
        leagues.dedup();
        leagues
            .into_iter()
            .map(|l| {
                let all: Vec<TeamId> = self.teams.iter().filter(|t| t.league == l).map(|t| t.id).collect();
                let divisions = self.standings().into_iter().filter(|x| x.0 == l).collect::<Vec<_>>();
                if divisions.len() == 3 {
                    let winners: Vec<TeamId> = divisions.iter().map(|d| d.2[0]).collect();
                    let mut field = self.standing_order(&winners);
                    let others: Vec<TeamId> = all.iter().copied().filter(|c| !winners.contains(c)).collect();
                    field.push(self.standing_order(&others)[0]);
                    field
                } else {
                    let order = self.standing_order(&all);
                    order[..if order.len() >= 4 { 4 } else { 2.min(order.len()) }].to_vec()
                }
            })
            .collect()
    }

    fn new_series(&self, name: String, high: TeamId, low: TeamId, best_of: u8) -> PlayoffSeries {
        PlayoffSeries { name, high, low, best_of, wins: [0, 0], games: Vec::new() }
    }

    fn league_name(&self, l: usize, leagues: usize) -> String {
        if leagues == 1 { "League".to_string() } else { crate::teams::LEAGUE_NAMES[l.min(1)].to_string() }
    }

    /// Make the next playoff round's series from the round just finished (or the first
    /// round). `false`: there is no next round; the champion is known.
    fn next_playoff_round(&mut self) -> bool {
        let Some(p) = self.playoffs.clone() else {
            let field = self.playoff_field();
            let n = field.len();
            let mut series = Vec::new();
            for (l, f) in field.iter().enumerate() {
                if f.len() >= 4 {
                    for (hi, lo) in [(0, 3), (1, 2)] {
                        series.push(self.new_series(format!("{} Division Series", self.league_name(l, n)), f[hi], f[lo], 5));
                    }
                }
            }
            let stage = if series.is_empty() { 2 } else { 1 };
            if series.is_empty() {
                for (l, f) in field.iter().enumerate().filter(|(_, f)| f.len() >= 2) {
                    series.push(self.new_series(format!("{} Championship Series", self.league_name(l, n)), f[0], f[1], 7));
                }
            }
            self.playoffs = Some(Playoffs { field, series, round_start: 0, stage, champion: None });
            return true;
        };
        let winners: Vec<TeamId> = p.series[p.round_start..].iter().map(|s| s.winner().expect("the round is over")).collect();
        let n = p.field.len();
        let mut next = Vec::new();
        match p.stage {
            1 => {
                // Two Division Series in each league: their winners meet, the better seed at home.
                for (l, pair) in winners.chunks(2).enumerate() {
                    let f = &p.field[l];
                    let seed = |c: TeamId| f.iter().position(|x| *x == c);
                    let (hi, lo) = if seed(pair[0]) < seed(pair[1]) { (pair[0], pair[1]) } else { (pair[1], pair[0]) };
                    next.push(self.new_series(format!("{} Championship Series", self.league_name(l, n)), hi, lo, 7));
                }
            }
            2 if winners.len() == 2 => {
                // Home field to the better regular-season record.
                let order = self.standing_order(&winners);
                next.push(self.new_series("Championship".to_string(), order[0], order[1], 7));
            }
            _ => {
                self.playoffs.as_mut().unwrap().champion = winners.first().copied();
                return false;
            }
        }
        let pl = self.playoffs.as_mut().unwrap();
        pl.round_start = pl.series.len();
        pl.series.extend(next);
        pl.stage += 1;
        true
    }

    fn needs_round(&self) -> bool {
        self.playoffs.as_ref().is_none_or(|p| p.series[p.round_start..].iter().all(|s| s.over()))
    }

    /// Advancing into a new playoff round consumes the rest day and
    /// the opener together. The office must preview that exact slate.
    pub fn next_day(&self) -> u16 {
        self.day + if self.season_over() { 0 } else if self.regular_season_over() && self.needs_round() { 2 } else { 1 }
    }

    pub fn next_playoff_games(&self) -> Vec<(TeamId, TeamId)> {
        if !self.regular_season_over() || self.season_over() {
            return Vec::new();
        }
        let mut preview;
        let league = if self.needs_round() {
            preview = self.clone();
            if !preview.next_playoff_round() { return Vec::new(); }
            &preview
        } else { self };
        let p = league.playoffs.as_ref().unwrap();
        p.series[p.round_start..].iter().filter(|s| !s.over()).map(PlayoffSeries::next_matchup).collect()
    }

    /// Play the next playoff day (league-spec §2.4 item 1): Division Series best of five
    /// (1 v 4, 2 v 3), League Championship best of seven, and with two leagues a Championship
    /// best of seven. One game a day in every open series, in parallel; one off day before
    /// each round. `false`: the playoffs are over (or the regular season is not).
    pub fn play_playoff_day(&mut self, threads: usize) -> Result<bool, DayError> {
        if !self.regular_season_over() || self.playoffs.as_ref().is_some_and(|p| p.champion.is_some()) {
            return Ok(false);
        }
        self.whole(|l| l.playoff_day(threads, None))
    }

    fn playoff_day(&mut self, threads: usize, managed: Option<Managed>) -> Result<bool, DayError> {
        let Some((open, jobs)) = self.playoff_morning()? else {
            return Ok(false);
        };
        self.play(&jobs, threads, managed)?;
        let n = self.games.len();
        for (k, i) in open.iter().enumerate() {
            let g = self.games[n - open.len() + k];
            let s = &mut self.playoffs.as_mut().unwrap().series[*i];
            let winner = if g.runs[1] > g.runs[0] {
                g.home
            } else {
                g.away
            };
            s.wins[(winner != s.high) as usize] += 1;
            s.games.push(g.game_id);
        }
        // The last game of the last round names the champion at once.
        let p = self.playoffs.as_ref().unwrap();
        if p.series[p.round_start..].iter().all(|s| s.over()) {
            let last_stage = p.stage == 3 || (p.stage == 2 && p.series.len() - p.round_start == 1);
            if last_stage {
                let c = p.series[p.round_start].winner();
                self.playoffs.as_mut().unwrap().champion = c;
                // Trades are open again (league-spec §7.4 item 2).
                if self.trade_window_open() {
                    self.cpu_trades();
                    self.week_offer();
                }
            }
        }
        Ok(true)
    }

    /// Everything of a playoff day that comes before its games: the open series, and a game in
    /// each. `None`: there is no round to play.
    fn playoff_morning(&mut self) -> Result<Option<PlayoffMorning>, DayError> {
        if self.needs_round() {
            if !self.next_playoff_round() {
                return Ok(None);
            }
            // One off day before the round.
            self.day += 1;
        }
        let p = self.playoffs.as_ref().unwrap();
        let open: Vec<usize> = (p.round_start..p.series.len()).filter(|i| !p.series[*i].over()).collect();
        // Playoff games are numbered from 10,000 in the order they are played (league-spec §4.5).
        let first_n = PLAYOFF_N + self.games.iter().filter(|g| g.playoff).count() as u32;
        if first_n + open.len() as u32 > FARM_N {
            return Err(DayError::TooManyGames);
        }
        let mut games = Vec::new();
        for (n, i) in (first_n..).zip(&open) {
            let s = &p.series[*i];
            let (home, away) = s.next_matchup();
            games.push((game_id(self.season, n), away, home));
        }
        self.day += 1;
        self.start_debut_clocks(&games);
        let jobs = self.jobs(self.day, &games, true);
        Ok(Some((open, jobs)))
    }

    /// Play the next day of the season, regular or playoff. `false`: the season is over. An
    /// error leaves the league as it was before the day.
    pub fn advance_day(&mut self, threads: usize) -> Result<bool, DayError> {
        Ok(self.play_day(threads)? || self.play_playoff_day(threads)?)
    }

    /// The next day with a game that a person managed. That game must be one of the day's.
    pub fn advance_managed_day(
        &mut self,
        threads: usize,
        managed: Managed,
    ) -> Result<bool, DayError> {
        if self.season_over() {
            return Ok(false);
        }
        self.whole(|l| {
            if l.regular_season_over() {
                l.playoff_day(threads, Some(managed))
            } else {
                l.regular_day(threads, Some(managed))
            }
        })
    }

    /// This club's game on the next league day, before its first pitch. It is the game that
    /// [`League::advance_day`] plays, with what a viewer draws. `None`: the club does not play.
    pub fn next_game_of(&self, club: TeamId) -> Result<Option<NextGame>, DayError> {
        if self.season_over() {
            return Ok(None);
        }
        let mut league = self.clone();
        let jobs = if league.regular_season_over() {
            league
                .playoff_morning()?
                .map(|(_, jobs)| jobs)
                .unwrap_or_default()
        } else {
            league.regular_morning()
        };
        let Some(j) = jobs
            .into_iter()
            .find(|j| !is_farm(j.game_id) && (j.away == club || j.home == club))
        else {
            return Ok(None);
        };
        let game = league.home_game(&j, true);
        Ok(Some(NextGame {
            league,
            game,
            game_id: j.game_id,
            day: j.day,
            away: j.away,
            home: j.home,
            playoff: j.playoff,
        }))
    }

    /// Play the playoffs to the champion.
    pub fn play_playoffs(&mut self, threads: usize) -> Result<(), DayError> {
        assert!(self.regular_season_over(), "the regular season is not over");
        while self.play_playoff_day(threads)? {}
        Ok(())
    }

    /// Play everything that is left of the season and the playoffs.
    pub fn play_out(&mut self, threads: usize) -> Result<(), DayError> {
        while self.advance_day(threads)? {}
        Ok(())
    }

    /// Canonical digest of what has been played: "two runs from one seed match".
    pub fn digest(&self) -> blake3::Hash {
        let mut e = Enc::new();
        e.bytes(self.schedule.digest().as_bytes());
        e.u16(self.day);
        e.u32(self.games.len() as u32);
        for g in &self.games {
            e.u32(g.game_id);
            e.u16(g.day);
            e.u16(g.home);
            e.u16(g.away);
            e.u16(g.runs[0]);
            e.u16(g.runs[1]);
            e.u32(g.starters[0]);
            e.u32(g.starters[1]);
            e.bytes(&g.digest);
        }
        for stats in [&self.stats, &self.post] {
            for (id, b) in &stats.bat {
                e.u32(*id);
                for v in [b.g, b.pa, b.ab, b.h, b.doubles, b.triples, b.hr, b.runs, b.rbi, b.bb, b.k, b.hbp, b.sf] {
                    e.u32(v);
                }
            }
            for (id, p) in &stats.pit {
                e.u32(*id);
                for v in [p.g, p.w, p.l, p.outs, p.bf, p.h, p.runs, p.bb, p.k, p.hr, p.hbp, p.pitches] {
                    e.u32(v);
                }
            }
            for (id, f) in &stats.field {
                e.u32(*id);
                for v in [f.g, f.chances, f.plays] {
                    e.u32(v);
                }
            }
        }
        if let Some(p) = &self.playoffs {
            e.u16(p.champion.unwrap_or(TeamId::MAX));
        }
        e.bytes(self.farm.schedule.digest().as_bytes());
        e.u32(self.farm.games.len() as u32);
        for g in &self.farm.games {
            e.u32(g.game_id);
            e.u16(g.runs[0]);
            e.u16(g.runs[1]);
            e.bytes(&g.digest);
        }
        self.books.encode(&mut e);
        e.u32(self.trades.len() as u32);
        self.trades.iter().for_each(|t| t.encode(&mut e));
        self.offers.iter().for_each(|x| x.encode(&mut e));
        e.u32(self.moves.len() as u32);
        self.moves.iter().for_each(|m| m.encode(&mut e));
        e.u32(self.ledger.len() as u32);
        self.ledger.iter().for_each(|x| x.encode(&mut e));
        for g in &self.gms {
            e.u8(g.personality as u8);
            e.u8(g.mode as u8);
        }
        self.managers.iter().for_each(|m| e.u8(*m as u8));
        self.skippers.encode(&mut e);
        self.encode_honors(&mut e);
        if self.dev.club_spread != 0.0 {
            e.u64(self.dev.club_spread.to_bits());
        }
        e.u8(self.fog.on as u8);
        for (_, x) in self.fog.numbers() {
            e.u64(x.to_bits());
        }
        for (id, x) in &self.exposure {
            e.u32(*id);
            e.u32(x.farm);
            e.u32(x.big);
        }
        e.digest()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_opposing_starter_sets_each_order() {
        use bb_observe::Hand::{Left, Right};
        let mut l = League::new(11, 4, 6).unwrap();
        // The standing orders, with nobody resting (`crate::rest` has its own tests).
        l.days_off = false;
        let jobs = l.jobs(1, &[(100_001, 1, 0), (150_000, 1, 0)], false);
        for line in l.lineups.iter_mut().chain(&mut l.farm.lineups) {
            line.vs_left = line.order;
            line.vs_left.reverse();
        }
        for job in &jobs {
            for hands in [[Left, Right], [Right, Left]] {
                for (id, hand) in job.starters.iter().zip(hands) {
                    l.people.get_mut(id).unwrap().player.throws = hand;
                }
                let spec = l.spec(job);
                spec.check().unwrap();
                for (i, club) in [job.away, job.home].into_iter().enumerate() {
                    let lines = if is_farm(job.game_id) { &l.farm.lineups } else { &l.lineups };
                    let actual = spec.rosters().teams[i].batting_order().map(|p| p.player_id);
                    assert_eq!(&actual, lines[club as usize].order_against(hands[1 - i]));
                }
            }
        }
    }

    #[test]
    fn a_seeded_league_plays_both_orders_through_the_playoffs() {
        let mut l = League::new(42, 8, 6).unwrap();
        let different = l.lineups.iter().filter(|line| line.order != line.vs_left).count();
        let moved = l.lineups.iter().flat_map(|line| line.order.iter().zip(&line.vs_left)).filter(|(r, l)| r != l).count();
        assert!(different > 0 && moved >= 2 * different);
        l.play_out(4).unwrap();
        assert!(l.season_over());
        for hand in [bb_observe::Hand::Left, bb_observe::Hand::Right] {
            assert!(l.games.iter().flat_map(|g| g.starters).any(|id| l.people[&id].player.throws == hand));
        }
        let runs: u32 = l.games.iter().flat_map(|g| g.runs).map(u32::from).sum();
        eprintln!("{different} clubs, {moved} batters move, {runs} runs in {} games", l.games.len());
    }

    #[test]
    fn each_major_and_farm_home_club_selects_its_park() {
        use bb_game::park;
        let mut league = League::new(11, 30, 162).unwrap();
        assert_eq!(league.teams.len(), park::COUNT as usize);
        for home in 0..park::COUNT {
            let away = (home + 1) % park::COUNT;
            let games = [(100_001, away, home), (150_000, away, home)];
            let site = park::get(home);
            let jobs = league.jobs(1, &games, false);
            assert_eq!(jobs.len(), games.len());
            for job in jobs {
                let game = league.home_game(&job, false);
                let weather = Conditions::seeded(league.seeds.season(1), home, job.day);
                assert_eq!(game.weather(), weather);
                assert_eq!(weather.elevation_ft, site.elevation_ft);
                let mut field = site.field;
                field.wet = weather.rain;
                assert_eq!(game.field(), &field);
                let log = game.log_through(0);
                let header = bb_schema::log::read(&log).unwrap().header;
                let saved = bb_stats::GameWeather::read(header).unwrap();
                assert_eq!(saved.park_index, Some(home));
                assert_eq!(
                    header.config().unwrap().park().unwrap().name(),
                    Some(site.name)
                );
            }
        }
    }

    #[test]
    fn unnamed_denver_game_replays_with_local_weather_on_cedar_hollow() {
        let mut league = League::new(11, 30, 162).unwrap();
        let denver = 27;
        let g = *league
            .schedule
            .games
            .iter()
            .find(|g| g.home == denver)
            .unwrap();
        league.day = g.day;
        let job = league.jobs(g.day, &[(g.game_id, g.away, g.home)], false)[0];
        // Before named parks, the league supplied local conditions alone.
        let weather = Conditions::seeded(league.seeds.season(1), denver, g.day);
        let mut original = bb_game::game::Game::from_legacy_league(
            league.seeds.game(1, g.game_id),
            false,
            &league.spec(&job),
            weather,
        )
        .unwrap();
        while original.step_pitch().is_some() {}
        let result = original.finish();
        assert!(result.complete);
        league
            .merge(
                GameRecord {
                    game_id: g.game_id,
                    day: g.day,
                    away: g.away,
                    home: denver,
                    starters: job.starters,
                    playoff: false,
                    weather: None,
                    runs: result.runs,
                    innings: result.innings,
                    digest: result.digest,
                    log_bytes: result.log.len() as u32,
                },
                &result.log,
            )
            .unwrap();
        let saved = league
            .games
            .iter()
            .find(|r| r.game_id == g.game_id)
            .unwrap()
            .weather
            .unwrap();
        assert_eq!(saved.park_index, None);
        assert_eq!(saved.elevation_ft, 5280);

        let mut replay = league.replay_today(denver).unwrap();
        assert_eq!(replay.weather(), weather);
        assert_eq!(replay.park_index(), bb_game::park::REFERENCE);
        let mut cedar = bb_game::park::get(bb_game::park::REFERENCE).field;
        cedar.wet = weather.rain;
        cedar.legacy_hops = true;
        assert_eq!(*replay.field(), cedar);
        while replay.step_pitch().is_some() {}
        assert_eq!(replay.finish().digest, result.digest);
    }

    /// A starter who pitched yesterday is skipped when the rotation is re-ranked (long test,
    /// 2026-12-15: starters started on back-to-back days after a trade or a re-ranking).
    #[test]
    fn a_starter_on_short_rest_is_skipped() {
        let mut l = League::new(11, 4, 6).unwrap();
        let rot = l.lineups[0].rotation.clone();
        let day = 10u16;
        // The one in turn (game 0) pitched yesterday.
        l.arms.entry(rot[0]).or_default().push(Outing { day: day - 1, game_id: 1, effort: 90.0, pitches: 90 });
        let games = [(1u32, 1u16, 0u16)];
        let jobs = l.jobs(day, &games, false);
        assert_eq!(jobs[0].starters[1], rot[1], "the home club skips the tired starter");
        // Four days later he is rested again: back in turn.
        let mut l2 = League::new(11, 4, 6).unwrap();
        l2.arms.entry(rot[0]).or_default().push(Outing { day: day - 4, game_id: 1, effort: 90.0, pitches: 90 });
        assert_eq!(l2.jobs(day, &games, false)[0].starters[1], rot[0]);
        // Nobody rested: the pitcher in turn starts anyway.
        let mut l3 = League::new(11, 4, 6).unwrap();
        for id in &rot {
            l3.arms.entry(*id).or_default().push(Outing { day: day - 1, game_id: 1, effort: 90.0, pitches: 90 });
        }
        assert_eq!(l3.jobs(day, &games, false)[0].starters[1], rot[0]);
    }

    /// League-spec §12 B1 test, on a small league: a season plays to a champion; two runs
    /// from one seed match whatever the thread count; the books balance.
    #[test]
    fn a_small_season_plays_and_repeats() {
        // One run on one thread to the end of the regular season; one on four threads through
        // the playoffs. The regular seasons must match.
        let mut b = League::new(11, 4, 6).unwrap();
        while b.play_day(1).unwrap() {}
        let mut a = League::new(11, 4, 6).unwrap();
        while a.play_day(4).unwrap() {}
        assert_eq!(a.digest(), b.digest());
        assert_eq!(a.games, b.games);
        assert_eq!(a.stats, b.stats);
        a.play_playoffs(4).unwrap();
        let regular: Vec<&GameRecord> = a.games.iter().filter(|g| !g.playoff).collect();
        assert_eq!(regular.len(), 12);
        // Every club played six games; wins equal losses; runs scored equal runs allowed.
        assert!(a.records.iter().all(|r| r.w + r.l == 6));
        assert_eq!(a.records.iter().map(|r| r.w).sum::<u32>(), a.records.iter().map(|r| r.l).sum::<u32>());
        assert_eq!(a.records.iter().map(|r| r.rs).sum::<u32>(), a.records.iter().map(|r| r.ra).sum::<u32>());
        assert_eq!(a.records.iter().map(|r| r.rs).sum::<u32>(), regular.iter().map(|g| (g.runs[0] + g.runs[1]) as u32).sum::<u32>());
        // Stats come from the logs and agree with the scores.
        assert_eq!(a.stats.bat.values().map(|b| b.runs).sum::<u32>(), a.records.iter().map(|r| r.rs).sum::<u32>());
        assert_eq!(a.stats.pit.values().map(|p| p.runs).sum::<u32>(), a.records.iter().map(|r| r.ra).sum::<u32>());
        assert_eq!(a.stats.pit.values().map(|p| p.w).sum::<u32>(), 12);
        assert_eq!(a.stats.bat.values().map(|b| b.k).sum::<u32>(), a.stats.pit.values().map(|p| p.k).sum::<u32>());
        assert!(a.stats.pit.values().map(|p| p.outs).sum::<u32>() >= 12 * 51);
        // Nobody bats who is not in a lineup, and a pitcher does not bat (the DH does).
        for id in a.stats.bat.keys() {
            assert!(!a.people[id].player.role.is_pitcher());
        }
        // Each club used its starters in turn (allowing for a trade or a short-rest skip when a
        // starter relieved as an emergency spare in an earlier game).
        for c in 0..4 {
            let club_games: Vec<&GameRecord> = regular
                .iter()
                .copied()
                .filter(|g| g.away as usize == c || g.home as usize == c)
                .collect();
            let starts: Vec<PlayerId> = club_games
                .iter()
                .map(|g| {
                    if g.away as usize == c {
                        g.starters[0]
                    } else {
                        g.starters[1]
                    }
                })
                .collect();
            let traded = a
                .trades
                .iter()
                .any(|t| t.offer.a as usize == c || t.offer.b as usize == c);
            let game6_day = club_games[5].day;
            let short_rest = a.arms.get(&starts[0]).is_some_and(|outs| {
                outs.iter()
                    .any(|o| o.day < game6_day && game6_day - o.day < MIN_STARTER_GAP)
            });
            if !traded && !short_rest {
                assert_eq!(starts[0], starts[5]);
                assert_eq!(
                    starts[..5]
                        .iter()
                        .collect::<std::collections::BTreeSet<_>>()
                        .len(),
                    5
                );
            }
        }
        // Playoffs: the best four, two best-of-five series, a best-of-seven final, a champion.
        let p = a.playoffs.as_ref().unwrap();
        assert_eq!(p.field.len(), 1);
        assert_eq!(p.field[0], a.standing_order(&[0, 1, 2, 3]));
        assert_eq!(p.series.len(), 3);
        assert!(p.series.iter().all(|s| s.over() && s.games.len() >= s.need() as usize && s.games.len() <= s.best_of as usize));
        assert_eq!(p.champion, p.series[2].winner());
        assert_eq!(a.games.iter().filter(|g| g.playoff).count(), p.series.iter().map(|s| s.games.len()).sum::<usize>());
        // Game ids (league-spec §4.5): the season, then 1, 2, 3, … in the regular season and
        // 10,000, 10,001, … in the playoffs. Each game's log names its game.
        let ids: Vec<u32> = a.games.iter().map(|g| g.game_id).collect();
        let playoff_games = a.games.len() as u32 - 12;
        assert_eq!(ids, (1..=12).chain(PLAYOFF_N..PLAYOFF_N + playoff_games).map(|n| 100_000 + n).collect::<Vec<_>>());
        assert!(a.games.iter().all(|g| g.playoff == crate::schedule::is_playoff(g.game_id) && !is_farm(g.game_id)));
        assert!(a.farm.games.iter().all(|g| is_farm(g.game_id) && crate::schedule::game_season(g.game_id) == 1));
        for (id, log) in &a.day_logs {
            assert_eq!(bb_schema::log::read(log).unwrap().header.game_id(), *id);
            let g = a.games.iter().chain(&a.farm.games).find(|g| g.game_id == *id).unwrap();
            assert_eq!(g.weather.unwrap().park_index, Some(g.home));
            assert_eq!(g.weather, bb_stats::box_score(log).unwrap().weather);
        }
        // Playoff games do not change the regular-season books.
        assert!(a.post.bat.values().map(|b| b.pa).sum::<u32>() > 0);
    }

    /// GitHub issues 8 (item 9) and 11 (item 5): a game that stopped at the game's inning
    /// budget has no winner. The day is refused before any result is merged, the league is
    /// as it was before the day, and no pitcher of a level game gets a win or a loss.
    #[test]
    fn a_game_with_no_winner_changes_nothing() {
        let mut l = League::new(5, 2, 3).unwrap();
        let before = (l.digest(), l.turn.clone(), l.records.clone(), l.day);
        let g = l.schedule.games[0];
        let job = l.clone().jobs(1, &[(g.game_id, g.away, g.home)], false)[0];
        let mut p = l.play_one(&job, None).unwrap();
        assert!(p.complete && p.record.runs[0] != p.record.runs[1]);
        let (log, starters) = (p.log.clone(), p.record.starters);
        p.complete = false;
        // The whole day step: the turn counters move, the games are played, one has no winner.
        let r = l.whole(|x| {
            x.jobs(1, &[(g.game_id, g.away, g.home)], false);
            x.day = 1;
            x.take_in(vec![p]).map(|_| true)
        });
        assert_eq!(r, Err(DayError::Incomplete { game_id: g.game_id }));
        assert_eq!((l.digest(), l.turn.clone(), l.records.clone(), l.day), before);
        assert!(l.games.is_empty() && l.stats.pit.is_empty() && l.day_logs.is_empty());
        // A level score gives no pitcher a win or a loss; a real score gives one of each.
        let (_, level, _) = lines_from_log(&log, starters, [3, 3]).unwrap();
        assert!(level.iter().all(|p| p.1.w == 0 && p.1.l == 0));
        let (_, real, _) = lines_from_log(&log, starters, [2, 5]).unwrap();
        assert_eq!((real.iter().map(|p| p.1.w).sum::<u32>(), real.iter().map(|p| p.1.l).sum::<u32>()), (1, 1));
        // The same day played for real is taken in.
        assert_eq!(l.play_day(2), Ok(true));
        assert_eq!((l.day, l.games.len()), (1, 1));
    }

    /// League-spec §3.3: a pitcher's load on a morning is his outings less each night's
    /// recovery; his recent pitches and days in a row come with it. And a day played records
    /// every pitcher who pitched, relievers included.
    #[test]
    fn a_pitchers_load_carries_from_day_to_day() {
        let mut l = League::new(5, 2, 3).unwrap();
        let id = *l.people.keys().next().unwrap();
        let rec = bb_agents::fatigue::recovery_for_grade(l.people[&id].attrs.grade(crate::attr::Attr::Recovery, l.people[&id].player.role));
        l.arms.insert(id, vec![Outing { day: 1, game_id: 1, effort: 88.0, pitches: 100 }, Outing { day: 3, game_id: 2, effort: 10.0, pitches: 12 }, Outing { day: 4, game_id: 3, effort: 8.0, pitches: 9 }]);
        let at5 = l.arm_load(id, 5);
        let want = ((88.0 - 2.0 * rec).max(0.0) + 10.0 - rec).max(0.0) + 8.0 - rec;
        assert!((at5.residual - want.max(0.0)).abs() < 1e-9, "{} vs {want}", at5.residual);
        assert_eq!((at5.pitches, at5.days_in_row), ([9, 12, 0, 100, 0], 2));
        assert_eq!(l.arm_load(id, 1), bb_agents::fatigue::ArmLoad::default());
        assert_eq!(l.arm_load(id, 30).residual, 0.0);
        // A real day: every pitcher of every game has an outing that day.
        let mut l = League::new(5, 2, 3).unwrap();
        assert!(l.play_day(2).unwrap());
        let pitched: usize = l.arms.values().filter(|v| v.iter().any(|o| o.day == 1)).count();
        let lines: usize = l.day_logs.iter().map(|(_, log)| bb_stats::box_score(log).unwrap().pitching.iter().map(|p| p.len()).sum::<usize>()).sum();
        assert!(pitched >= 2 && pitched == lines, "{pitched} pitchers with outings, {lines} pitching lines");
    }

    /// GitHub issue 8, item 6: the club list has 30 names. A larger league is refused
    /// before anything is made; so is a season with more games than one level has ids for.
    #[test]
    fn a_league_too_large_is_refused() {
        assert_eq!(League::new(1, 32, 3).err(), Some(ScheduleError::TooManyClubs { most: 30 }));
        assert_eq!(League::new(1, 30, 700).err(), Some(ScheduleError::TooManyGames { games: 10_500, most: 9_999 }));
        assert_eq!(League::new(1, 3, 6).err(), Some(ScheduleError::OddTeams));
    }

    #[test]
    fn standings_break_ties_by_head_to_head_then_runs_then_a_draw() {
        let mut l = League::new(2, 4, 6).unwrap();
        let rec = |w, l, rs, ra| ClubRecord { w, l, rs, ra, home_w: 0, home_l: 0 };
        l.records = vec![rec(3, 3, 20, 20), rec(4, 2, 30, 20), rec(3, 3, 25, 20), rec(2, 4, 10, 25)];
        // 0 and 2 are level; 0 won their games.
        l.wins[0][2] = 2;
        l.wins[2][0] = 1;
        assert_eq!(l.standing_order(&[0, 1, 2, 3]), vec![1, 0, 2, 3]);
        // Level head to head: run difference decides.
        l.wins[2][0] = 2;
        assert_eq!(l.standing_order(&[0, 1, 2, 3]), vec![1, 2, 0, 3]);
        // Level in everything: the keyed draw decides, the same way every time.
        l.records[2] = rec(3, 3, 20, 20);
        let a = l.standing_order(&[0, 1, 2, 3]);
        assert_eq!(a, l.standing_order(&[3, 2, 1, 0]));
        assert_eq!((a[0], a[3]), (1, 3));
    }

    /// A rookie's clock starts at his debut: a game of his club, on the day it is played
    /// (review finding 6). Off days start nobody's clock, and the playoffs count.
    #[test]
    fn a_rookie_clock_starts_on_a_game_day_of_his_club_and_in_the_playoffs() {
        let find_rookie_swap = |l: &League| {
            for c in 0..l.clubs.len() {
                let club = c as TeamId;
                for up in l.farm_players(club) {
                    if l.books.contracts.get(&up).is_some_and(|k| k.unclocked()) {
                        let pitcher = l.people[&up].player.role.is_pitcher();
                        if let Some(&down) = l.active[c]
                            .iter()
                            .find(|id| l.people[id].player.role.is_pitcher() == pitcher)
                        {
                            return (club, up, down);
                        }
                    }
                }
            }
            panic!("expected at least one unclocked rookie on a farm roster");
        };
        // (1, 2, 12): promoted after day 9, the next days include an off day of his club.
        let mut l = League::new(1, 2, 12).unwrap();
        for _ in 0..9 {
            assert!(l.play_day(1).unwrap());
        }
        let (c, rookie, down) = find_rookie_swap(&l);
        assert!(l.books.contracts[&rookie].unclocked());
        l.swap_levels(c, rookie, down).unwrap();
        while l.books.contracts[&rookie].unclocked() {
            let day = l.day + 1;
            assert!(l.play_day(1).unwrap(), "his clock never started");
            let plays = l
                .schedule
                .games_on(day)
                .iter()
                .any(|g| g.home == c || g.away == c);
            assert_eq!(
                !l.books.contracts[&rookie].unclocked(),
                plays,
                "day {day}: the clock started on a day his club had no game"
            );
        }
        assert_eq!(l.books.contracts[&rookie].clock_start, Some(1));
        // (1, 2, 1): promoted after the only regular game, his debut is a playoff game.
        let mut l = League::new(1, 2, 1).unwrap();
        assert!(l.play_day(1).unwrap());
        let (c, rookie, down) = find_rookie_swap(&l);
        l.swap_levels(c, rookie, down).unwrap();
        assert!(l.books.contracts[&rookie].unclocked());
        l.play_playoffs(1).unwrap();
        assert!(l.games.iter().any(|g| g.playoff));
        assert!(
            !l.books.contracts[&rookie].unclocked(),
            "a playoff game was no debut"
        );
    }

    #[test]
    fn league_startup_uses_fog_and_difficulty_and_matches_truth_when_off() {
        use crate::scout::{Difficulty, FogConfig};
        let off = League::with_fog(5, 6, 6, FogConfig::off()).unwrap();
        let zero = League::with_fog(5, 6, 6, FogConfig::default().scaled(0.0)).unwrap();
        let normal = League::new(5, 6, 6).unwrap();
        let easy = League::with_fog(5, 6, 6, Difficulty::Easy.fog()).unwrap();
        let hard = League::with_fog(5, 6, 6, Difficulty::Hard.fog()).unwrap();

        let model = ValueModel::first();
        let s_truth = crate::bootstrap::startup(
            &Seeds::new(5),
            6,
            1,
            &BootConfig::for_teams(6),
            &GenConfig::default(),
            &DevConfig::default(),
            &model,
        );
        let truth_clubs: Vec<Vec<PlayerId>> = s_truth
            .clubs
            .iter()
            .map(|c| c.iter().map(|p| p.player).collect())
            .collect();
        let truth_pre: Vec<Lineup> = truth_clubs
            .iter()
            .map(|c| crate::lineup::auto_lineup_of(&s_truth.people, c, &model).unwrap())
            .collect();
        let truth_active: Vec<Vec<PlayerId>> = truth_clubs
            .iter()
            .zip(&truth_pre)
            .map(|(c, l)| crate::lineup::auto_active(&s_truth.people, c, l, &model, 1))
            .collect();
        let truth_lineups: Vec<Lineup> = truth_active
            .iter()
            .map(|a| crate::lineup::auto_lineup_of(&s_truth.people, a, &model).unwrap())
            .collect();
        assert_eq!(off.clubs, truth_clubs);
        assert_eq!(off.lineups, truth_lineups);
        assert_eq!(off.active, truth_active);
        // Scaled(0.0) has zero uncertainty and matches fog-off rosters, lineups, and active 26s.
        assert_eq!(zero.clubs, off.clubs);
        assert_eq!(zero.lineups, off.lineups);
        assert_eq!(zero.active, off.active);

        // Fog on changes clubs/lineups/active 26 from truth, and different difficulty levels can
        // produce distinct decisions because their scouting bands differ.
        assert!(normal.fog.on);
        assert_ne!(
            (&normal.clubs, &normal.lineups, &normal.active),
            (&off.clubs, &off.lineups, &off.active)
        );
        assert_ne!(
            (&easy.clubs, &easy.lineups, &easy.active),
            (&hard.clubs, &hard.lineups, &hard.active)
        );
        for l in [&normal, &easy, &hard] {
            for t in 0..6 {
                assert!(l.levels_whole(t));
                assert_eq!(l.clubs[t as usize].len(), 46);
                assert!(l.books.payroll(t, &l.clubs[t as usize], 1) <= l.money.cap);
            }
        }
    }

    /// A save from before games had a start time still reads, and its games have no sun.
    #[test]
    fn a_first_version_derived_row_reads_with_no_start_time() {
        let weather = bb_stats::GameWeather {
            park_index: Some(4),
            temp_f: 71,
            first_pitch_min: 790,
            league_day: 12,
            sunny: true,
            ..Default::default()
        };
        let row = DerivedGame {
            weather: Some(weather),
            outings: vec![],
            fielding: vec![],
        };
        let new = row.encode();
        assert_eq!(DerivedGame::decode(&new).unwrap().weather, Some(weather));
        // The three new facts take five bytes, ahead of the two empty lists.
        let end = new.len() - 8;
        let mut old = [&new[..end - 5], &new[end..]].concat();
        old[0] = 1;
        let old_weather = bb_stats::GameWeather {
            first_pitch_min: 0,
            league_day: 0,
            sunny: false,
            ..weather
        };
        assert_eq!(
            DerivedGame::decode(&old).unwrap().weather,
            Some(old_weather)
        );
        assert!(DerivedGame::decode(&[DERIVED_ROW_VERSION + 1]).is_err());
    }
}
