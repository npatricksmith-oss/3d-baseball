//! `sim-cli league`: the league layer from the command line (league-spec §11, L18).

use bb_league::attr::Attr;
use bb_league::bootstrap::{BootConfig, Startup, startup};
use bb_league::develop::DevConfig;
use bb_league::generate::GenConfig;
use bb_league::role::Role;
use bb_league::stream::Seeds;
use bb_league::value::ValueModel;
use clap::{Args, Subcommand};

#[derive(Args)]
pub struct LeagueArgs {
    #[command(subcommand)]
    cmd: LeagueCmd,
}

#[derive(Subcommand)]
enum LeagueCmd {
    /// Build the startup history and the startup draft, and report the league that results
    /// (league-spec §5.6; build step B0).
    Startup(StartupArgs),
    /// Play games between the startup clubs and compare the league's rates with the Tier B
    /// envelope (league-spec §4.4 item 2; build step B0).
    Gate(GateArgs),
    /// "More is never worse" with varied players (league-spec §4.4 item 3; PLAN §13.2): raise
    /// one attribute of one side and replay the same games.
    More(MoreArgs),
    /// Make a season's schedule and check it (league-spec §2.2).
    Schedule(ScheduleArgs),
    /// Play a season and the playoffs (league-spec §2.3, §2.4; build step B1).
    Season(SeasonArgs),
    /// Make a new league and write it to a save file (league-spec §9; build step B2).
    New(NewArgs),
    /// Open a save, play league days and commit each one.
    Advance(AdvanceArgs),
    /// Open a save and print where the league stands.
    Status(FileArgs),
    /// Check a save without migrating it or repairing its statistics.
    Verify(FileArgs),
    /// List the restore points of a save, or go back to one as a new save (league-spec §9.4
    /// item 6). The save itself stays as it is.
    Restore(RestoreArgs),
    /// Write a table of a season as CSV, for a spreadsheet (league-spec §9.10 item 3).
    Export(ExportArgs),
    /// Write the event log of one game to a `.bbev` file (data-formats §4.1).
    ExportLog(ExportLogArgs),
    /// Print one club's scouting reports on the players of a club (league-spec §8; build
    /// step B7): each grade with its range, and the potential.
    Scout(ScoutArgs),
    /// Print the history pages of a save (league-spec §2.4 item 3; build step B8): the
    /// champions, the awards, the record book, the Hall of Fame and the news.
    History(HistoryArgs),
}

#[derive(Args)]
pub struct HistoryArgs {
    #[arg(long)]
    file: std::path::PathBuf,
    /// Only the news that names this club (a number from 0; leave out for all the news).
    #[arg(long)]
    team: Option<u16>,
}

#[derive(Args)]
pub struct NewArgs {
    /// The save file to make (`.bbl`).
    #[arg(long)]
    file: std::path::PathBuf,
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 30)]
    teams: u16,
    #[arg(long, default_value_t = 162)]
    games: u16,
}

#[derive(Args)]
pub struct AdvanceArgs {
    #[arg(long)]
    file: std::path::PathBuf,
    /// League days to play (default: to the end of the season and the playoffs).
    #[arg(long)]
    days: Option<u32>,
    /// Seasons to finish. A save whose season is over runs its offseason first (step B3).
    #[arg(long, default_value_t = 1)]
    seasons: u32,
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Args)]
pub struct FileArgs {
    #[arg(long)]
    file: std::path::PathBuf,
}

#[derive(Args)]
pub struct RestoreArgs {
    #[arg(long)]
    file: std::path::PathBuf,
    /// The point to go back to, by the name in the list (`season-2-start`).
    #[arg(long, requires = "to")]
    point: Option<String>,
    /// The new save to make from it (`.bbl`).
    #[arg(long, requires = "point")]
    to: Option<std::path::PathBuf>,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum TableArg {
    Batting,
    Pitching,
    Games,
    Transactions,
    Players,
}

#[derive(Args)]
pub struct ExportArgs {
    #[arg(long)]
    file: std::path::PathBuf,
    /// The season (default: the season in progress).
    #[arg(long)]
    season: Option<i32>,
    #[arg(long, value_enum)]
    table: TableArg,
    /// The new file to write (default: print the table).
    #[arg(long)]
    out: Option<std::path::PathBuf>,
}

#[derive(Args)]
pub struct ExportLogArgs {
    #[arg(long)]
    file: std::path::PathBuf,
    /// The game's id (see `league export --table games`).
    #[arg(long)]
    game_id: u32,
    /// The new file to write (default: `game-<id>.bbev`).
    #[arg(long)]
    out: Option<std::path::PathBuf>,
}

#[derive(Args)]
pub struct ScoutArgs {
    #[arg(long)]
    file: std::path::PathBuf,
    /// The club whose scouts report (a number from 0; leave out for the public view).
    #[arg(long)]
    team: Option<u16>,
    /// The club whose players are shown.
    #[arg(long, default_value_t = 0)]
    of: u16,
    /// How many players to show (the club's best by the report first).
    #[arg(long, default_value_t = 12)]
    players: usize,
}

#[derive(Args)]
pub struct ScheduleArgs {
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 1)]
    season: i32,
    /// Print this club's schedule (index from 0).
    #[arg(long)]
    club: Option<u16>,
}

#[derive(Args)]
pub struct SeasonArgs {
    #[arg(long, default_value_t = 1)]
    seed: u64,
    /// Clubs: 30 plays the full 162-game schedule; another even number is a small test league.
    #[arg(long, default_value_t = 30)]
    teams: u16,
    /// Games for each club (a small league).
    #[arg(long, default_value_t = 162)]
    games: u16,
    /// Stop after this league day (default: play the season and the playoffs).
    #[arg(long)]
    days: Option<u16>,
    /// Seasons to play, with an offseason between them (build step B3).
    #[arg(long, default_value_t = 1)]
    seasons: u32,
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Args)]
pub struct GateArgs {
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 30)]
    teams: u16,
    #[arg(long, default_value_t = 1000)]
    games: usize,
    /// Worker threads (default: every core).
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Args)]
pub struct MoreArgs {
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 30)]
    teams: u16,
    /// Games replayed for each attribute.
    #[arg(long, default_value_t = 100)]
    games: usize,
    /// Grade points added to the attribute.
    #[arg(long, default_value_t = 20.0)]
    step: f64,
    /// Only these attributes (names as printed), comma separated.
    #[arg(long)]
    only: Option<String>,
    #[arg(long)]
    threads: Option<usize>,
}

#[derive(Args)]
pub struct StartupArgs {
    #[arg(long, default_value_t = 1)]
    seed: u64,
    #[arg(long, default_value_t = 30)]
    teams: u16,
    /// Virtual draft classes in the startup history.
    #[arg(long)]
    classes: Option<u32>,
    /// Print this club's roster (index from 0).
    #[arg(long)]
    club: Option<usize>,
}

pub fn run(a: LeagueArgs) {
    match a.cmd {
        LeagueCmd::Startup(s) => startup_report(s),
        LeagueCmd::Gate(g) => gate(g),
        LeagueCmd::More(m) => more(m),
        LeagueCmd::Schedule(x) => schedule(x),
        LeagueCmd::Season(x) => season(x),
        LeagueCmd::New(x) => new_save(x),
        LeagueCmd::Advance(x) => advance(x),
        LeagueCmd::Status(x) => status(x),
        LeagueCmd::Verify(x) => verify(x),
        LeagueCmd::Restore(x) => finish(restore(x)),
        LeagueCmd::Export(x) => finish(export(x)),
        LeagueCmd::ExportLog(x) => finish(export_log(x)),
        LeagueCmd::Scout(x) => scout(x),
        LeagueCmd::History(x) => history(x),
    }
}

/// The history pages as text.
fn history_text(l: &bb_league::season::League, team: Option<u16>) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    let club = |t: u16| l.teams.get(t as usize).map_or("no club".to_string(), |x| x.name());
    let runs = |tenths: i32| format!("{:+.1}", tenths as f64 / 10.0);
    let _ = writeln!(out, "Champions");
    for h in &l.history {
        let _ = writeln!(out, "  season {:>3}: {}", h.season, h.champion.map_or("none".to_string(), club));
    }
    let _ = writeln!(out, "\nAwards (the number is runs above a replacement player, the WAR of the stats tables in runs; for a Gold Glove, range runs above the average of the position)");
    for a in &l.awards {
        let _ = writeln!(out, "  season {:>3}, league {}: {:<22} {:<24} {:<24} {:>6}", a.season, a.league + 1, a.title(), l.name_of(a.player), club(a.team), runs(a.score));
    }
    let _ = writeln!(out, "\nRecord book (finished seasons)");
    for r in l.records() {
        let when = r.season.map_or(String::new(), |s| format!(", season {s}"));
        let _ = writeln!(out, "  {:<52} {:>8.*}  {}{when}", r.title, r.digits, r.value, r.name);
    }
    let _ = writeln!(out, "\nHall of Fame (the bar is a career of {} runs above a replacement player)", l.hall_bar() / 10);
    for h in &l.hall {
        let role = l.alumni.get(&h.player).map_or("", |a| a.role.code());
        let _ = writeln!(out, "  {:<24} {:<3} left after season {}, {} seasons, {} runs", l.name_of(h.player), role, h.inducted, h.seasons, runs(h.score));
    }
    if l.hall.is_empty() {
        let _ = writeln!(out, "  no member yet");
    }
    let _ = writeln!(out, "\nNews{}", team.map_or(String::new(), |t| format!(" of the {}", club(t))));
    for n in l.news(team) {
        let _ = writeln!(out, "  {n}");
    }
    out
}

fn history(a: HistoryArgs) {
    match bb_league::save::Save::open(&a.file) {
        Ok((_, l)) if a.team.is_some_and(|t| t as usize >= l.teams.len()) => println!("no club {}", a.team.unwrap_or(0)),
        Ok((_, l)) => print!("{}", history_text(&l, a.team)),
        Err(e) => println!("{e}"),
    }
}

fn mean(v: &[f64]) -> f64 {
    if v.is_empty() { f64::NAN } else { v.iter().sum::<f64>() / v.len() as f64 }
}

pub fn build(seed: u64, teams: u16, classes: Option<u32>) -> Startup {
    let mut cfg = BootConfig::for_teams(teams);
    if let Some(c) = classes {
        cfg.classes = c;
    }
    startup(&Seeds::new(seed), teams, 1, &cfg, &GenConfig::default(), &DevConfig::default(), &ValueModel::first())
}

fn startup_report(a: StartupArgs) {
    let t0 = std::time::Instant::now();
    let s = build(a.seed, a.teams, a.classes);
    let model = ValueModel::first();
    println!("league seed {}, {} clubs: {} live players ({} rostered, {} free agents), next player id {}; digest {}", a.seed, a.teams, s.people.len(), s.clubs.iter().map(|c| c.len()).sum::<usize>(), s.free_agents.len(), s.next_player_id, &s.digest().to_hex()[..16]);
    println!("left the game in each virtual year: {:?}", s.left_by_year);
    let rostered: std::collections::BTreeSet<u32> = s.clubs.iter().flatten().map(|p| p.player).collect();
    println!("\n{:<4}{:>7}{:>9}{:>8}{:>9}{:>9}", "role", "live", "rostered", "age", "Value", "FA Value");
    for role in Role::ALL {
        let of: Vec<_> = s.people.values().filter(|p| p.player.role == role).collect();
        let r: Vec<_> = of.iter().filter(|p| rostered.contains(&p.player.id)).collect();
        let fa: Vec<f64> = of.iter().filter(|p| !rostered.contains(&p.player.id)).map(|p| p.value(&model)).collect();
        println!("{:<4}{:>7}{:>9}{:>8.1}{:>9.1}{:>9.1}", role.code(), of.len(), r.len(), mean(&r.iter().map(|p| p.player.age(1) as f64).collect::<Vec<_>>()), mean(&r.iter().map(|p| p.value(&model)).collect::<Vec<_>>()), mean(&fa));
    }
    let off: usize = s.clubs.iter().flatten().filter(|p| s.people[&p.player].player.role != p.slot).count();
    println!("players in another role's slot: {off}");
    let mut hist = std::collections::BTreeMap::new();
    for p in s.people.values().filter(|p| rostered.contains(&p.player.id)) {
        *hist.entry(p.player.age(1)).or_insert(0u32) += 1;
    }
    println!("rostered players by age: {hist:?}");
    // The league's level on the fixed scale (grade 50 = agent-models §10).
    println!("\nmean grade of the rostered players (fixed scale, 50 = agent-models §10):");
    let hitters: Vec<_> = s.people.values().filter(|p| rostered.contains(&p.player.id) && !p.player.role.is_pitcher()).collect();
    let pitchers: Vec<_> = s.people.values().filter(|p| rostered.contains(&p.player.id) && p.player.role.is_pitcher()).collect();
    let g = |set: &[&bb_league::bootstrap::Person], at: Attr| mean(&set.iter().map(|p| p.attrs.grade(at, p.player.role)).collect::<Vec<_>>());
    print!("  hitters: ");
    for at in [Attr::BatSpeed, Attr::Vision, Attr::Timing, Attr::Discipline, Attr::BatControl, Attr::Speed, Attr::Reaction, Attr::Hands, Attr::ReadSkill, Attr::Composure] {
        print!(" {} {:.1}", at.name(), g(&hitters, at));
    }
    print!("\n  pitchers:");
    for at in [Attr::ArmSpeed, Attr::Command, Attr::SpinCapacity, Attr::Extension, Attr::Stamina, Attr::PitchCraft] {
        print!(" {} {:.1}", at.name(), g(&pitchers, at));
    }
    println!();
    let totals: Vec<f64> = s.clubs.iter().map(|c| c.iter().map(|p| s.people[&p.player].value(&model)).sum()).collect();
    println!("club total Value: min {:.0}, max {:.0}", totals.iter().cloned().fold(f64::MAX, f64::min), totals.iter().cloned().fold(f64::MIN, f64::max));
    if let Some(c) = a.club {
        println!("\nclub {c} (draft slot {}):", s.draft_order.iter().position(|t| *t as usize == c).map_or(0, |i| i + 1));
        println!("{:>5} {:<4}{:<4}{:<22}{:>4} {:<4}{:>7}  type, traits", "pick", "slot", "role", "name", "age", "B/T", "Value");
        for p in &s.clubs[c] {
            let x = &s.people[&p.player];
            let bt = format!("{}/{}", match x.player.bats { bb_observe::Bats::Left => "L", bb_observe::Bats::Right => "R", bb_observe::Bats::Switch => "S" }, if x.player.throws == bb_observe::Hand::Left { "L" } else { "R" });
            println!("{:>5} {:<4}{:<4}{:<22}{:>4} {:<4}{:>7.1}  {} {}", p.overall, p.slot.code(), x.player.role.code(), x.player.full_name(), x.player.age(1), bt, x.value(&model), x.player.archetype.name(x.player.throws), x.player.traits.names().join(", "));
        }
    }
    println!("\ntime {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
}

/// What a lab keeps of one game.
#[derive(Clone, Default)]
struct Summary {
    runs: [u16; 2],
    pa: u32,
    k: u32,
    bb: u32,
    hbp: u32,
    hr: u32,
    pitches: u32,
    bip: u32,
    hits: u32,
    ev_sum: f64,
    innings: u8,
    complete: bool,
    warnings: usize,
    digest: [u8; 32],
}

impl Summary {
    fn of(r: &bb_game::game::GameResult) -> Self {
        Self {
            runs: r.runs,
            pa: r.pa,
            k: r.k,
            bb: r.bb,
            hbp: r.hbp,
            hr: r.hr,
            pitches: r.pitches,
            bip: r.bip_detail.len() as u32,
            hits: r.bip_detail.iter().filter(|b| b.hit).count() as u32,
            ev_sum: r.bip_detail.iter().map(|b| b.exit_speed_mps).sum(),
            innings: r.innings,
            complete: r.complete,
            warnings: r.warnings.len(),
            digest: r.digest,
        }
    }
}

use bb_league::runner::par_map;

fn threads(n: Option<usize>) -> usize {
    n.unwrap_or_else(bb_league::runner::all_threads)
}

/// One lab game: who plays whom, and each side's starter.
struct Job {
    game_id: u32,
    away: usize,
    home: usize,
    starters: [u32; 2],
}

/// A round-robin list of games: in each round every club is away once and home once, against
/// a different club each round; each club's starters take their turns.
fn lab_games(lineups: &[bb_league::lineup::Lineup], games: usize) -> Vec<Job> {
    let t = lineups.len();
    let mut played = vec![0usize; t];
    (0..games)
        .map(|g| {
            let away = g % t;
            let home = (away + 1 + (g / t) % (t - 1)) % t;
            let starters = [lineups[away].starter(played[away]), lineups[home].starter(played[home])];
            played[away] += 1;
            played[home] += 1;
            Job { game_id: g as u32, away, home, starters }
        })
        .collect()
}

fn lineups_of(s: &Startup, model: &ValueModel) -> Vec<bb_league::lineup::Lineup> {
    s.clubs.iter().map(|c| bb_league::lineup::auto_lineup_of(&s.people, &c.iter().map(|p| p.player).collect::<Vec<_>>(), model).expect("a startup club has a lineup")).collect()
}

fn band(name: &str, value: f64, lo: f64, hi: f64, target: &str) -> bool {
    let ok = (lo..=hi).contains(&value);
    println!("  {:<22}{:>8.2}   envelope {lo}–{hi}, target {target}: {}", name, value, if ok { "inside" } else { "OUTSIDE" });
    ok
}

fn gate(a: GateArgs) {
    let t0 = std::time::Instant::now();
    let s = build(a.seed, a.teams, None);
    let model = ValueModel::first();
    let lineups = lineups_of(&s, &model);
    let seeds = Seeds::new(a.seed);
    let jobs = lab_games(&lineups, a.games);
    let n_threads = threads(a.threads);
    let rs = par_map(&jobs, n_threads, |j| {
        let spec = bb_game::spec::GameSpec { teams: [lineups[j.away].team_spec(&format!("Club {}", j.away), &s.people, j.starters[0], s.people[&j.starters[1]].player.throws), lineups[j.home].team_spec(&format!("Club {}", j.home), &s.people, j.starters[1], s.people[&j.starters[0]].player.throws)], game_id: 0 };
        Summary::of(&bb_game::spec::simulate_spec(seeds.game(1, j.game_id), &spec).expect("a legal lineup"))
    });
    let n = rs.len() as f64;
    let sum = |f: &dyn Fn(&Summary) -> f64| rs.iter().map(f).sum::<f64>();
    let pa = sum(&|r| r.pa as f64);
    println!("league seed {}, {} clubs, {} games between the startup clubs (9 fielders and a DH a side; the starter pitches the whole game)", a.seed, a.teams, rs.len());
    println!("Tier B envelope (calibration-targets §5, §6):");
    let mut ok = true;
    ok &= band("runs/team-game", sum(&|r| (r.runs[0] + r.runs[1]) as f64) / (2.0 * n), 3.5, 5.5, "4.4");
    ok &= band("K%", 100.0 * sum(&|r| r.k as f64) / pa, 15.0, 28.0, "22.5");
    ok &= band("BB%", 100.0 * sum(&|r| r.bb as f64) / pa, 5.0, 12.0, "8.3");
    ok &= band("HR/team-game", sum(&|r| r.hr as f64) / (2.0 * n), 0.6, 1.6, "1.1");
    println!("  {}", if ok { "all four inside the envelope" } else { "NOT all inside the envelope" });
    println!("HR/PA {:.2}%, HBP {:.1}%, PA/team-game {:.1}, pitches/PA {:.2}, hits on balls in play {:.3}", 100.0 * sum(&|r| r.hr as f64) / pa, 100.0 * sum(&|r| r.hbp as f64) / pa, pa / (2.0 * n), sum(&|r| r.pitches as f64) / pa, sum(&|r| r.hits as f64) / sum(&|r| r.bip as f64));
    let mph = |v: f64| v / 0.44704;
    println!("mean exit speed of balls in play {:.1} mph (MLB about 88–89)", mph(sum(&|r| r.ev_sum) / sum(&|r| r.bip as f64)));
    let fb: f64 = jobs.iter().flat_map(|j| j.starters).map(|id| s.people[&id].attrs.get(Attr::ArmSpeed)).sum::<f64>() / (2.0 * n);
    println!("mean fastball release speed of the starters used {:.1} mph (grade 50 is 93.5)", mph(fb));
    println!("extra-inning games {}, not finished {}, games with a rules warning {}", rs.iter().filter(|r| r.innings > 9).count(), rs.iter().filter(|r| !r.complete).count(), rs.iter().filter(|r| r.warnings > 0).count());
    // Club spread.
    let t = lineups.len();
    let (mut w, mut g, mut rf, mut ra) = (vec![0u32; t], vec![0u32; t], vec![0u32; t], vec![0u32; t]);
    for (j, r) in jobs.iter().zip(&rs) {
        for (side, club) in [(0, j.away), (1, j.home)] {
            g[club] += 1;
            rf[club] += r.runs[side] as u32;
            ra[club] += r.runs[1 - side] as u32;
            w[club] += (r.runs[side] > r.runs[1 - side]) as u32;
        }
    }
    let pct: Vec<f64> = (0..t).map(|c| w[c] as f64 / g[c].max(1) as f64).collect();
    let rpg: Vec<f64> = (0..t).map(|c| rf[c] as f64 / g[c].max(1) as f64).collect();
    let rapg: Vec<f64> = (0..t).map(|c| ra[c] as f64 / g[c].max(1) as f64).collect();
    let mm = |v: &[f64]| (v.iter().cloned().fold(f64::MAX, f64::min), v.iter().cloned().fold(f64::MIN, f64::max));
    println!("clubs ({} games each): win share {:.3}–{:.3}; runs scored a game {:.2}–{:.2}; runs allowed a game {:.2}–{:.2}", g[0], mm(&pct).0, mm(&pct).1, mm(&rpg).0, mm(&rpg).1, mm(&rapg).0, mm(&rapg).1);
    println!("home wins {:.1}%", 100.0 * rs.iter().filter(|r| r.runs[1] > r.runs[0]).count() as f64 / n);
    let mut h = bb_league::player::Enc::default();
    for r in &rs {
        h.bytes(&r.digest);
    }
    println!("digest of the {} game digests: {}", rs.len(), &h.digest().to_hex()[..16]);
    let el = t0.elapsed().as_secs_f64();
    println!("time {:.0} s wall on {} threads ({:.0} ms per game per core)", el, n_threads, el * 1e3 * n_threads as f64 / n);
}

/// The attributes a game uses today, by whose they are (`bb_league::game_spec`).
const MORE_BAT: [Attr; 10] = [Attr::BatSpeed, Attr::QuickHands, Attr::BatControl, Attr::Timing, Attr::Adjustability, Attr::Vision, Attr::SpinRecognition, Attr::Discipline, Attr::Speed, Attr::Acceleration];
const MORE_PITCH: [Attr; 4] = [Attr::ArmSpeed, Attr::SpinCapacity, Attr::Command, Attr::Extension];
const MORE_FIELD: [Attr; 10] = [Attr::Speed, Attr::Acceleration, Attr::Agility, Attr::Reaction, Attr::Hands, Attr::ArmStrength, Attr::ArmAccuracy, Attr::Transfer, Attr::ReadSkill, Attr::Anticipation];

fn more(a: MoreArgs) {
    let t0 = std::time::Instant::now();
    let s = build(a.seed, a.teams, None);
    let model = ValueModel::first();
    let lineups = lineups_of(&s, &model);
    let seeds = Seeds::new(a.seed);
    let jobs = lab_games(&lineups, a.games);
    let n_threads = threads(a.threads);
    // The away side of each game is the side that gets more. `who`: 0 its batters (and their
    // legs on the bases), 1 its pitcher, 2 its nine fielders.
    let play = |change: Option<(u8, Attr)>| -> Vec<f64> {
        par_map(&jobs, n_threads, |j| {
            let mut away = lineups[j.away].team_spec("Away", &s.people, j.starters[0], s.people[&j.starters[1]].player.throws);
            if let Some((who, attr)) = change {
                let raised = |id: u32| {
                    let mut p = s.people[&id].clone();
                    let role = p.player.role;
                    p.attrs.set(attr, bb_league::attr::value_of(attr, role, p.attrs.grade(attr, role) + a.step));
                    p
                };
                let all: Vec<(usize, bool)> = (0..9).map(|i| (i, false)).chain([(0, true)]).collect();
                for (i, is_dh) in all {
                    // A side with no DH has nobody in that place: the pitcher bats.
                    let Some(slot) = (if is_dh { away.dh.as_mut() } else { Some(&mut away.fielders[i]) }) else { continue };
                    let better = bb_league::game_spec::player_spec(&raised(slot.who.player_id), slot.who.position, slot.who.batting_order, slot.who.number);
                    match who {
                        0 => {
                            slot.batter = better.batter;
                            slot.perception = better.perception;
                            slot.discipline = better.discipline;
                            slot.run_speed = better.run_speed;
                            slot.run_tau = better.run_tau;
                        }
                        1 => slot.pitcher = better.pitcher,
                        _ => slot.fielder = better.fielder,
                    }
                }
            }
            let spec = bb_game::spec::GameSpec { teams: [away, lineups[j.home].team_spec("Home", &s.people, j.starters[1], s.people[&j.starters[0]].player.throws)], game_id: 0 };
            let r = bb_game::spec::simulate_spec(seeds.game(1, j.game_id), &spec).expect("a legal lineup");
            r.runs[0] as f64 - r.runs[1] as f64
        })
    };
    println!("league seed {}, {} clubs: the same {} games, the away side with {:+} grade points in one attribute", a.seed, a.teams, jobs.len(), a.step);
    println!("change in the away side's run difference a game (runs scored less runs allowed), mean and standard error:");
    let base = play(None);
    let only: Option<Vec<String>> = a.only.as_ref().map(|o| o.split(',').map(|x| x.trim().to_string()).collect());
    let mut worse = 0;
    for (who, label, attrs) in [(0u8, "batters", &MORE_BAT[..]), (1, "pitcher", &MORE_PITCH[..]), (2, "fielders", &MORE_FIELD[..])] {
        for attr in attrs {
            if only.as_ref().is_some_and(|o| !o.iter().any(|x| x == attr.name())) {
                continue;
            }
            let with = play(Some((who, *attr)));
            let d: Vec<f64> = with.iter().zip(&base).map(|(x, y)| x - y).collect();
            let m = mean(&d);
            let se = (d.iter().map(|x| (x - m) * (x - m)).sum::<f64>() / (d.len() as f64 - 1.0).max(1.0) / d.len() as f64).sqrt();
            let verdict = if m < -2.0 * se {
                worse += 1;
                "WORSE"
            } else if m > 2.0 * se {
                "better"
            } else {
                "no clear change"
            };
            println!("  {:<9}{:<17}{:>+7.2} ± {:.2}   {}", label, attr.name(), m, se, verdict);
        }
    }
    println!("{}", if worse == 0 { "no attribute made its side clearly worse" } else { "AT LEAST ONE ATTRIBUTE MADE ITS SIDE WORSE" });
    println!("time {:.0} s wall on {} threads", t0.elapsed().as_secs_f64(), n_threads);
}

fn schedule(a: ScheduleArgs) {
    use bb_league::schedule::{full_season, validate_full};
    let teams = bb_league::teams::default_teams();
    let t0 = std::time::Instant::now();
    let s = match full_season(&teams, &Seeds::new(a.seed), a.season) {
        Ok(s) => s,
        Err(e) => {
            println!("no schedule: {e:?}");
            return;
        }
    };
    println!("league seed {}, season {}: {} games in {} series and {} rounds over {} days (attempt {}); hash {}", a.seed, a.season, s.games.len(), s.series.len(), s.rounds, s.days, s.attempt + 1, &s.digest().to_hex()[..16]);
    match validate_full(&s, &teams) {
        Ok(()) => println!("the validator passes it"),
        Err(f) => println!("THE VALIDATOR FINDS {} FAULTS: {:?}", f.len(), &f[..f.len().min(10)]),
    }
    let by_len = |n: u8| s.series.iter().filter(|x| x.games == n).count();
    println!("series of 2, 3 and 4 games: {}, {}, {}; busiest day {} games; days with no game {}", by_len(2), by_len(3), by_len(4), (1..=s.days).map(|d| s.games_on(d).len()).max().unwrap_or(0), (1..=s.days).filter(|d| s.games_on(*d).is_empty()).count());
    if let Some(c) = a.club.filter(|c| (*c as usize) < teams.len()) {
        println!("\n{}:", teams[c as usize].name());
        for x in s.series.iter().filter(|x| x.home == c || x.away == c) {
            let (at, other) = if x.home == c { ("v ", x.away) } else { ("at", x.home) };
            println!("  days {:>3}–{:<3} {} {:<28} {} games", x.first_day, x.first_day + x.games as u16 - 1, at, teams[other as usize].name(), x.games);
        }
    }
    println!("time {:.0} ms", t0.elapsed().as_secs_f64() * 1e3);
}

fn season(a: SeasonArgs) {
    use bb_league::season::League;
    let t0 = std::time::Instant::now();
    let n_threads = threads(a.threads);
    let mut l = match League::new(a.seed, a.teams, a.games) {
        Ok(l) => l,
        Err(e) => {
            println!("no league: {e:?}");
            return;
        }
    };
    println!("league seed {}: {} clubs, {} games on the schedule over {} days; set up in {:.1} s", a.seed, l.teams.len(), l.schedule.games.len(), l.schedule.days, t0.elapsed().as_secs_f64());
    let cfg = bb_league::offseason::OffConfig::default();
    for n in 1..=a.seasons.max(1) {
        let t1 = std::time::Instant::now();
        let done = match a.days {
            // The day count is checked before a day is played: "--days 0" plays nothing.
            Some(d) if a.seasons <= 1 => loop {
                if l.day >= d {
                    break Ok(());
                }
                match l.play_day(n_threads) {
                    Ok(true) => {}
                    Ok(false) => break Ok(()),
                    Err(e) => break Err(e),
                }
            },
            _ => l.play_out(n_threads),
        };
        if let Err(e) = done {
            println!("season {} stopped after league day {}: {e:?}", l.season, l.day);
            break;
        }
        let el = t1.elapsed().as_secs_f64();
        // The time is for every game played: the farm league's games run in the same batches.
        let played = (l.games.len() + l.farm.games.len()).max(1) as f64;
        println!("season {}: played {} games and {} farm games to league day {} in {:.0} s on {} threads: {:.0} ms a game on one core; mean log {:.0} bytes", l.season, l.games.len(), l.farm.games.len(), l.day, el, n_threads, el * 1e3 * n_threads as f64 / played, l.games.iter().chain(&l.farm.games).map(|g| g.log_bytes as f64).sum::<f64>() / played);
        if n == a.seasons.max(1) {
            break;
        }
        let s = l.summary();
        let lv = s.level;
        println!("  champion {}; {:.2} runs, K {:.1}%, BB {:.1}%, HR {:.2}; rostered: age {:.2}, fastball {:.1} mph, bat {:.1} mph, sprint {:.2} ft/s", s.champion.map_or("none".to_string(), |c| l.teams[c as usize].name()), s.runs_per_team_game, s.k_pct, s.bb_pct, s.hr_per_team_game, lv.mean_age, lv.fastball_mps * 2.236936, lv.bat_speed_mps * 2.236936, lv.sprint_mps * 3.28084);
        let trades = l.trades.len();
        match l.offseason(&cfg) {
            Ok(rep) => {
                println!("  trades: {trades}");
                println!("  offseason: {} retired ({} unsigned, {} old), {} drafted, {} cut, {} signed ({} of them undrafted players of the class), {} free agents", rep.retired_unsigned.len() + rep.retired_old.len(), rep.retired_unsigned.len(), rep.retired_old.len(), rep.drafted.len(), rep.cut.len(), rep.signed.len() + rep.undrafted.len(), rep.undrafted.len(), l.free_agents.len());
                println!("{}", money_line(&l, &rep));
            }
            Err(e) => {
                println!("the offseason after season {} was refused: {e:?}", l.season);
                break;
            }
        }
    }
    print_league(&l);
}

/// One playoff series as it stands: "beat" only when a club has clinched; before that, who
/// leads or that the series is level.
fn series_line(s: &bb_league::season::PlayoffSeries, name: &dyn Fn(u16) -> String) -> String {
    let (hi, lo) = (s.wins[0].max(s.wins[1]), s.wins[0].min(s.wins[1]));
    let games = |n: u8| if n == 1 { "1 game".to_string() } else { format!("{n} games") };
    match s.winner() {
        Some(w) => format!("{} beat {}, {} to {}", name(w), name(if w == s.high { s.low } else { s.high }), games(hi), lo),
        None if hi == 0 => format!("{} v {}, best of {}, not started", name(s.high), name(s.low), s.best_of),
        None if hi == lo => format!("{} and {} are level, {} each (best of {})", name(s.high), name(s.low), games(hi), s.best_of),
        None => {
            let (ahead, behind) = if s.wins[0] > s.wins[1] { (s.high, s.low) } else { (s.low, s.high) };
            format!("{} lead {}, {} to {} (best of {})", name(ahead), name(behind), games(hi), lo, s.best_of)
        }
    }
}

/// Standings, league rates, leaders and playoffs of a league as it stands.
/// The money of an offseason in one line (league-spec §6): the contracts that ended, the
/// market, and the clubs' payrolls for the new season.
fn money_line(l: &bb_league::season::League, rep: &bb_league::offseason::OffseasonReport) -> String {
    use bb_league::money::show;
    let mut pay: Vec<u32> = l.clubs.iter().enumerate().map(|(t, c)| l.books.payroll(t as u16, c, l.season)).collect();
    pay.sort_unstable();
    format!(
        "  money: {} contracts ended ({} re-signed, {} to the market); free agency signed {} in rounds and {} after; cuts left {} of dead money; payroll for season {}: {} lowest, {} median, {} highest (cap {})",
        rep.resigned.len() + rep.released.len(),
        rep.resigned.len(),
        rep.released.len(),
        rep.fa_signed.len(),
        rep.signed.len(),
        show(rep.dead_money),
        l.season,
        show(pay[0]),
        show(pay[pay.len() / 2]),
        show(pay[pay.len() - 1]),
        show(l.money.cap)
    )
}

fn print_league(l: &bb_league::season::League) {
    println!("\nStandings");
    for (lg, dv, clubs) in l.standings() {
        if l.teams.len() == 30 {
            println!("{} {}", bb_league::teams::LEAGUE_NAMES[lg as usize], bb_league::teams::DIVISION_NAMES[dv as usize]);
        }
        println!("  {:<26}{:>4}{:>4}{:>7}{:>6}{:>6}{:>8}", "", "W", "L", "Pct", "RS", "RA", "Home");
        for c in clubs {
            let r = &l.records[c as usize];
            println!("  {:<26}{:>4}{:>4}{:>7.3}{:>6}{:>6}{:>5}-{}", l.teams[c as usize].name(), r.w, r.l, r.pct(), r.rs, r.ra, r.home_w, r.home_l);
        }
    }
    let games: u32 = l.records.iter().map(|r| r.w + r.l).sum::<u32>() / 2;
    let (pa, k, bb, hr, runs) = l.stats.bat.values().fold((0u32, 0u32, 0u32, 0u32, 0u32), |x, b| (x.0 + b.pa, x.1 + b.k, x.2 + b.bb, x.3 + b.hr, x.4 + b.runs));
    println!("\nLeague: {:.2} runs a team a game, K {:.1}%, BB {:.1}%, HR {:.2} a team a game, batting average {:.3}", runs as f64 / (2.0 * games.max(1) as f64), 100.0 * k as f64 / pa.max(1) as f64, 100.0 * bb as f64 / pa.max(1) as f64, hr as f64 / (2.0 * games.max(1) as f64), l.stats.bat.values().map(|b| b.h).sum::<u32>() as f64 / l.stats.bat.values().map(|b| b.ab).sum::<u32>().max(1) as f64);
    let club_of: std::collections::BTreeMap<u32, usize> = l.clubs.iter().enumerate().flat_map(|(c, ids)| ids.iter().map(move |id| (*id, c))).collect();
    let who = |id: &u32| format!("{} ({})", l.people[id].player.full_name(), club_of.get(id).map_or("FA", |c| l.teams[*c].abbr.as_str()));
    let team_games = l.records.iter().map(|r| r.w + r.l).max().unwrap_or(0);
    let qualified: Vec<(&u32, &bb_league::season::BatStat)> = l.stats.bat.iter().filter(|(_, b)| b.pa as f64 >= 3.1 * team_games as f64).collect();
    let top = |title: &str, mut v: Vec<(String, f64)>, digits: usize, least: bool| {
        v.sort_by(|a, b| if least { a.1.total_cmp(&b.1) } else { b.1.total_cmp(&a.1) });
        println!("  {title}: {}", v.iter().take(5).map(|(n, x)| format!("{n} {x:.digits$}")).collect::<Vec<_>>().join("; "));
    };
    println!("\nLeaders");
    top("batting average", qualified.iter().map(|(id, b)| (who(id), b.avg())).collect(), 3, false);
    top("home runs", l.stats.bat.iter().map(|(id, b)| (who(id), b.hr as f64)).collect(), 0, false);
    top("runs batted in", l.stats.bat.iter().map(|(id, b)| (who(id), b.rbi as f64)).collect(), 0, false);
    top("OPS", qualified.iter().map(|(id, b)| (who(id), b.ops())).collect(), 3, false);
    top("wins", l.stats.pit.iter().map(|(id, p)| (who(id), p.w as f64)).collect(), 0, false);
    top("strikeouts", l.stats.pit.iter().map(|(id, p)| (who(id), p.k as f64)).collect(), 0, false);
    top("runs allowed per nine innings", l.stats.pit.iter().filter(|(_, p)| p.outs as f64 >= 3.0 * team_games as f64).map(|(id, p)| (who(id), p.ra9())).collect(), 2, true);
    if !l.farm.games.is_empty() {
        let f = &l.farm;
        let (pa, k, bb, runs) = f.stats.bat.values().fold((0u32, 0u32, 0u32, 0u32), |x, b| (x.0 + b.pa, x.1 + b.k, x.2 + b.bb, x.3 + b.runs));
        let mut order: Vec<usize> = (0..f.records.len()).collect();
        order.sort_by(|a, b| f.records[*b].pct().total_cmp(&f.records[*a].pct()).then(a.cmp(b)));
        println!("\nFarm league: {} of {} games played; {:.2} runs a team a game, K {:.1}%, BB {:.1}%", f.games.len(), f.schedule.games.len(), runs as f64 / (2.0 * f.games.len() as f64), 100.0 * k as f64 / pa.max(1) as f64, 100.0 * bb as f64 / pa.max(1) as f64);
        println!("  best records: {}", order.iter().take(5).map(|c| format!("{} {}-{}", l.teams[*c].abbr, f.records[*c].w, f.records[*c].l)).collect::<Vec<_>>().join("; "));
    }
    if let Some(p) = &l.playoffs {
        println!("\nPlayoffs");
        for s in &p.series {
            println!("  {}: {}", s.name, series_line(s, &|c| l.teams[c as usize].name()));
        }
        if let Some(c) = p.champion {
            println!("  Champion: {}", l.teams[c as usize].name());
        }
    }
    println!("\nClubs: payroll for season {} (cap {}), contracts, general manager", l.season, bb_league::money::show(l.money.cap));
    for (t, club) in l.clubs.iter().enumerate() {
        let dead = l.books.dead.get(&(t as u16, l.season)).copied().unwrap_or(0);
        println!("  {:<26}{:>8}  (dead {:>6})  {:>2} contracts  {} / {}", l.teams[t].name(), bb_league::money::show(l.books.payroll(t as u16, club, l.season)), bb_league::money::show(dead), club.len(), l.gms[t].personality.name(), l.gms[t].mode.name());
    }
    // Trades of this season (league-spec §7.4). A player cut or signed to keep a club at 46
    // contracts is named after the trade.
    println!("\nTrades this season: {}{}", l.trades.len(), if l.trade_window_open() { "" } else { " (the window is closed)" });
    let name = |id: &u32| {
        let p = &l.people[id].player;
        format!("{} ({:?}, {})", p.full_name(), p.role, p.age(l.season))
    };
    let goods = |t: u16, ids: &[u32], picks: &[bb_league::picks::Pick]| {
        let picks = picks.iter().map(|p| l.pick_name(t, *p));
        ids.iter()
            .map(name)
            .chain(picks)
            .collect::<Vec<_>>()
            .join(", ")
    };
    for r in &l.trades {
        let (a, b) = (r.offer.a as usize, r.offer.b as usize);
        println!(
            "  day {:>3}: {} send {} to {} for {}",
            r.day,
            l.teams[a].abbr,
            goods(r.offer.a, &r.offer.a_gives, &r.offer.a_picks),
            l.teams[b].abbr,
            goods(r.offer.b, &r.offer.b_gives, &r.offer.b_picks)
        );
        for (what, list) in [("cut", &r.cut), ("signed", &r.signed)] {
            for (t, id) in list {
                println!("           {} {what} {}", l.teams[*t as usize].abbr, name(id));
            }
        }
    }
    println!("\nseason digest {}", &l.digest().to_hex()[..16]);
}

fn new_save(a: NewArgs) {
    use bb_league::save::Save;
    let l = match bb_league::season::League::new(a.seed, a.teams, a.games) {
        Ok(l) => l,
        Err(e) => return println!("no league: {e:?}"),
    };
    match Save::create(&a.file, &l) {
        Ok(_) => println!("made {}: league seed {}, {} clubs, {} players, {} games on the schedule over {} days", a.file.display(), a.seed, l.teams.len(), l.people.len(), l.schedule.games.len(), l.schedule.days),
        Err(e) => println!("{e}"),
    }
}

fn advance(a: AdvanceArgs) {
    use bb_league::save::Save;
    let (mut save, mut l) = match Save::open(&a.file) {
        Ok(x) => x,
        Err(e) => return println!("{e}"),
    };
    let n_threads = threads(a.threads);
    let (t0, from) = (std::time::Instant::now(), (l.season, l.day));
    let cfg = bb_league::offseason::OffConfig::default();
    let mut left = a.days.unwrap_or(u32::MAX);
    let (mut played, mut finished) = (0usize, 0u32);
    // Each day and each offseason forgets the fault of the one before.
    let tell = |save: &bb_league::save::Save| {
        if let Some(e) = save.restore_fault() {
            println!("no restore point: {e}");
        }
    };
    loop {
        if l.season_over() {
            // No day to play: the offseason is not run either ("--days 0" changes nothing).
            if left == 0 || finished >= a.seasons.max(1) {
                break;
            }
            let s = l.summary();
            let trades = l.trades.len();
            match save.offseason(&mut l, &cfg) {
                Ok(rep) => {
                    println!("season {}: {trades} trades", s.season);
                    println!("season {} over: champion {}; {:.2} runs a team a game. Offseason: {} retired, {} drafted, {} cut, {} signed", s.season, s.champion.map_or("none".to_string(), |c| l.teams[c as usize].name()), s.runs_per_team_game, rep.retired_unsigned.len() + rep.retired_old.len(), rep.drafted.len(), rep.cut.len(), rep.signed.len() + rep.undrafted.len());
                    println!("{}", money_line(&l, &rep));
                    tell(&save);
                }
                Err(e) => return println!("{e}"),
            }
        }
        while left > 0 {
            // Every game of the day is counted, the farm league's too.
            let before = l.games.len() + l.farm.games.len();
            match save.advance_day(&mut l, n_threads) {
                Ok(true) => {
                    left -= 1;
                    played += l.games.len() + l.farm.games.len() - before;
                    tell(&save);
                }
                Ok(false) => break,
                Err(e) => return println!("{e}"),
            }
        }
        if left == 0 || !l.season_over() {
            break;
        }
        finished += 1;
        if finished >= a.seasons.max(1) {
            break;
        }
    }
    let el = t0.elapsed().as_secs_f64();
    println!("season {} day {} to season {} day {}: {} games (farm games counted) in {:.0} s on {} threads ({:.0} ms a game on one core)", from.0, from.1, l.season, l.day, played, el, n_threads, el * 1e3 * n_threads as f64 / played.max(1) as f64);
    print_league(&l);
    println!("\nseason digest {}; day chain {}", &l.digest().to_hex()[..16], save.chain().iter().take(8).map(|b| format!("{b:02x}")).collect::<String>());
}

fn status(a: FileArgs) {
    match bb_league::save::Save::open(&a.file) {
        Ok((save, l)) => {
            println!("{}: season {}, league day {} of {}, {} games played{}", a.file.display(), l.season, l.day, l.schedule.days, l.games.len(), if l.playoffs.as_ref().is_some_and(|p| p.champion.is_some()) { ", season over" } else { "" });
            print_league(&l);
            println!("\nseason digest {}; day chain {}", &l.digest().to_hex()[..16], save.chain().iter().take(8).map(|b| format!("{b:02x}")).collect::<String>());
        }
        Err(e) => println!("{e}"),
    }
}

/// One club's scouting reports on another club's players.
fn scout(a: ScoutArgs) {
    use bb_league::attr::Attr;
    let (_, l) = match bb_league::save::Save::open(&a.file) {
        Ok(x) => x,
        Err(e) => return println!("{e}"),
    };
    let Some(club) = l.clubs.get(a.of as usize) else { return println!("no club {}", a.of) };
    let team = a.team.unwrap_or(bb_league::scout::PUBLIC);
    if a.team.is_some_and(|t| t as usize >= l.teams.len()) {
        return println!("no club {team}");
    }
    let (lens, model) = (l.lens(), ValueModel::first());
    let who = if team == bb_league::scout::PUBLIC { "the public view".to_string() } else { format!("the scouts of {}", l.teams[team as usize].name()) };
    println!("{} as {who} see them (fog {}). A grade is shown as center (low-high); a measured value is exact.", l.teams[a.of as usize].name(), if l.fog.on { "on" } else { "off" });
    let mut ids: Vec<u32> = club.clone();
    ids.sort_by(|x, y| lens.view(team, *y).value(&model).total_cmp(&lens.view(team, *x).value(&model)).then(x.cmp(y)));
    for id in ids.iter().take(a.players) {
        let p = lens.player(*id);
        let shown: &[Attr] = if p.role.is_pitcher() { &[Attr::ArmSpeed, Attr::Command, Attr::PitchCraft, Attr::Stamina] } else { &[Attr::BatSpeed, Attr::Speed, Attr::BatControl, Attr::Vision, Attr::Discipline, Attr::Hands] };
        println!("  {:<22} {:?}, {}", p.full_name(), p.role, p.age(l.season));
        for attr in shown {
            println!("    {:<12} now {:<12} potential {}", attr.name(), lens.reading(team, *id, *attr).show(), lens.potential(team, *id, *attr).show());
        }
    }
}

fn verify(a: FileArgs) {
    use bb_league::save::{SCHEMA_VERSION, Save, SaveError};
    let t0 = std::time::Instant::now();
    match Save::open_read_only(&a.file).and_then(|(save, _)| {
        let report = save.verify()?;
        if report.faults.is_empty() && report.schema_version < SCHEMA_VERSION {
            return Err(SaveError::NeedsMigration { found: report.schema_version });
        }
        Ok((report, save.state_digest()?))
    }) {
        Ok((rep, digest)) => {
            let size = std::fs::metadata(&a.file).map(|m| m.len()).unwrap_or(0);
            println!("{}: {} games on {} days; logs {:.1} MB raw, {:.1} MB stored ({:.1} to 1); file {:.1} MB", a.file.display(), rep.games, rep.days, rep.log_bytes_raw as f64 / 1e6, rep.log_bytes_stored as f64 / 1e6, rep.log_bytes_raw as f64 / rep.log_bytes_stored.max(1) as f64, size as f64 / 1e6);
            if rep.faults.is_empty() {
                println!("the save is good; full-state digest {}", digest.iter().take(8).map(|b| format!("{b:02x}")).collect::<String>());
            } else {
                println!("THE SAVE HAS {} FAULTS:", rep.faults.len());
                rep.faults.iter().take(20).for_each(|f| println!("  {f}"));
            }
            println!("time {:.1} s", t0.elapsed().as_secs_f64());
        }
        Err(e) => println!("{e}"),
    }
}

/// Say what went wrong where a table that is printed cannot swallow it, and fail.
fn finish(done: Result<(), String>) {
    if let Err(e) = done {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn restore(a: RestoreArgs) -> Result<(), String> {
    use bb_league::save::Save;
    let points = bb_league::restore::points(&a.file);
    let (Some(name), Some(to)) = (a.point, a.to) else {
        if points.is_empty() {
            println!(
                "no restore points yet: a league makes one at the start and at the end of each season"
            );
        }
        for p in points {
            println!("{:<16} {}", p.name(), p.path.display());
        }
        return Ok(());
    };
    let point = points.iter().find(|p| p.name() == name);
    let point = point.ok_or(format!("no restore point {name}"))?;
    let (save, _) = Save::open_read_only(&point.path).map_err(|e| e.to_string())?;
    save.copy_to(&to).map_err(|e| e.to_string())?;
    // Read the copy back before anyone relies on it.
    let (_, l) = Save::open(&to).map_err(|e| e.to_string())?;
    println!(
        "made {}: season {}, league day {}",
        to.display(),
        l.season,
        l.day
    );
    Ok(())
}

/// Write a file that is not there yet.
fn write_new(path: &std::path::Path, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let file = std::fs::File::create_new(path);
    let written = file.and_then(|mut f| f.write_all(bytes));
    written.map_err(|e| format!("{}: {e}", path.display()))
}

fn export(a: ExportArgs) -> Result<(), String> {
    use bb_league::export::{Table, csv};
    let (save, l) = bb_league::save::Save::open_read_only(&a.file).map_err(|e| e.to_string())?;
    let season = a.season.unwrap_or(l.season);
    if !(1..=l.season).contains(&season) {
        return Err(format!("the league has seasons 1 to {}", l.season));
    }
    let table = match a.table {
        TableArg::Batting => Table::Batting,
        TableArg::Pitching => Table::Pitching,
        TableArg::Games => Table::Games,
        TableArg::Transactions => Table::Transactions,
        TableArg::Players => Table::Players,
    };
    let text = csv(&save, &l, season, table).map_err(|e| e.to_string())?;
    let Some(out) = a.out else {
        print!("{text}");
        return Ok(());
    };
    write_new(&out, text.as_bytes())?;
    println!("made {}: {} rows", out.display(), text.lines().count() - 1);
    Ok(())
}

fn export_log(a: ExportLogArgs) -> Result<(), String> {
    let (save, _) = bb_league::save::Save::open_read_only(&a.file).map_err(|e| e.to_string())?;
    let season = bb_league::schedule::game_season(a.game_id);
    let log = save
        .game_log(season, a.game_id)
        .map_err(|e| e.to_string())?;
    let log = log.ok_or(format!("no game {} in this save", a.game_id))?;
    let name = || format!("game-{}.bbev", a.game_id).into();
    let out = a.out.unwrap_or_else(name);
    write_new(&out, &log)?;
    println!("made {}: {} bytes", out.display(), log.len());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bb_league::player::PlayerId;
    use bb_league::save::Save;
    use bb_league::season::{League, PlayoffSeries};
    use bb_league::trade::Offer;

    fn series(wins: [u8; 2]) -> PlayoffSeries {
        PlayoffSeries { name: "Championship".to_string(), high: 4, low: 9, best_of: 7, wins, games: Vec::new() }
    }

    /// GitHub issue #8 item 8: "beat" is said only of a series that a club has won.
    #[test]
    fn a_series_line_says_beat_only_after_a_clinch() {
        let name = |t: u16| format!("T{t}");
        let s = series([0, 0]);
        let need = s.best_of / 2 + 1;
        assert!(series_line(&s, &name).ends_with("not started"));
        if need >= 2 {
            let level = series_line(&series([1, 1]), &name);
            assert!(level.contains("are level") && !level.contains("beat"), "{level}");
            let lead = series_line(&series([0, 1]), &name);
            assert!(lead.starts_with(&format!("T{} lead T{}", s.low, s.high)) && !lead.contains("beat"), "{lead}");
        }
        let won = series_line(&series([need, 0]), &name);
        assert!(won.starts_with(&format!("T{} beat T{}", s.high, s.low)), "{won}");
    }

    /// GitHub issue #11 item 8: "--days 0" on a finished season must not run the offseason.
    #[test]
    fn advance_with_no_days_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("bb_cli_days0_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("small.bbl");
        let _ = std::fs::remove_file(&file);
        let l = League::new(3, 2, 3).unwrap();
        Save::create(&file, &l).unwrap();
        advance(AdvanceArgs { file: file.clone(), days: None, seasons: 1, threads: Some(2) });
        let (save, done) = Save::open(&file).unwrap();
        assert!(done.season_over() && done.season == 1);
        let before = save.state_digest().unwrap();
        drop(save);
        advance(AdvanceArgs { file: file.clone(), days: Some(0), seasons: 1, threads: Some(2) });
        let (save, after) = Save::open(&file).unwrap();
        assert_eq!(after.season, 1, "the offseason ran with no day asked for");
        assert_eq!(save.state_digest().unwrap(), before);
        assert!(save.verify().unwrap().faults.is_empty());
        drop(save);
        // With days asked for, the offseason runs and the next season starts.
        advance(AdvanceArgs { file: file.clone(), days: Some(1), seasons: 2, threads: Some(2) });
        let (_, next) = Save::open(&file).unwrap();
        assert_eq!((next.season, next.day), (2, 1));
        // The history pages of the finished season print (build step B8).
        let text = history_text(&next, None);
        for part in ["Champions", "season   1:", "Most Valuable Player", "Gold Glove (SS)", "Record book", "home runs in a season", "Hall of Fame", "are the champions"] {
            assert!(text.contains(part), "no {part:?} in:\n{text}");
        }
        assert!(history_text(&next, Some(0)).len() < text.len());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// GitHub issue #23 item 9: the league page names a player a trade cut (his stats stay,
    /// he is on no club) instead of panicking.
    #[test]
    fn the_league_page_names_a_released_player() {
        let mut l = League::new(3, 2, 3).unwrap();
        assert!(l.play_day(1).unwrap());
        // Two players for one, so that a club must cut a man who has batted.
        let (offer, cut) = {
            let floor = l.floor();
            let batted = |id: &PlayerId| l.stats.bat.contains_key(id);
            let cut_by = |o: &Offer| -> Option<PlayerId> {
                floor.legal(o).ok()?;
                let cut = floor.settle(o.b, &o.b_gives, &o.a_gives).cut;
                cut.into_iter().find(|id| batted(id))
            };
            [(0, 1), (1, 0)]
                .into_iter()
                .flat_map(|(a, b)| {
                    let (from, to) = (&l.clubs[a as usize], &l.clubs[b as usize]);
                    let pairs = from.iter().enumerate();
                    let pairs =
                        pairs.flat_map(move |(i, x)| from[..i].iter().map(move |y| [*x, *y]));
                    pairs.flat_map(move |two| {
                        to.iter().map(move |one| Offer {
                            a,
                            b,
                            a_gives: two.to_vec(),
                            b_gives: vec![*one],
                            ..Offer::default()
                        })
                    })
                })
                .find_map(|o| cut_by(&o).map(|cut| (o, cut)))
                .expect("a trade that cuts a man who has batted")
        };
        l.trade(&offer).unwrap();
        assert!(l.free_agents.contains(&cut) && l.stats.bat.contains_key(&cut));
        l.play_out(1).unwrap();
        print_league(&l);
    }
}
