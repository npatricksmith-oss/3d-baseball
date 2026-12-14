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
        println!("{:>5} {:<4}{:<4}{:<22}{:>4} {:<4}{:>7}  {}", "pick", "slot", "role", "name", "age", "B/T", "Value", "type, traits");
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

/// Run `f` over `jobs` on `threads` workers; the results are in job order whatever the timing.
fn par_map<J: Sync, R: Send>(jobs: &[J], threads: usize, f: impl Fn(&J) -> R + Sync) -> Vec<R> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut out: Vec<(usize, R)> = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads.max(1))
            .map(|_| {
                s.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= jobs.len() {
                            return mine;
                        }
                        mine.push((i, f(&jobs[i])));
                    }
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|x| x.0);
    out.into_iter().map(|x| x.1).collect()
}

fn threads(n: Option<usize>) -> usize {
    n.unwrap_or_else(|| std::thread::available_parallelism().map_or(4, |x| x.get()))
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
        let spec = bb_game::spec::GameSpec { teams: [lineups[j.away].team_spec(&format!("Club {}", j.away), &s.people, j.starters[0]), lineups[j.home].team_spec(&format!("Club {}", j.home), &s.people, j.starters[1])] };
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
            let mut away = lineups[j.away].team_spec("Away", &s.people, j.starters[0]);
            if let Some((who, attr)) = change {
                let raised = |id: u32| {
                    let mut p = s.people[&id].clone();
                    let role = p.player.role;
                    p.attrs.set(attr, bb_league::attr::value_of(attr, role, p.attrs.grade(attr, role) + a.step));
                    p
                };
                let all: Vec<(usize, bool)> = (0..9).map(|i| (i, false)).chain([(0, true)]).collect();
                for (i, is_dh) in all {
                    let slot = if is_dh { away.dh.as_mut().unwrap() } else { &mut away.fielders[i] };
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
            let spec = bb_game::spec::GameSpec { teams: [away, lineups[j.home].team_spec("Home", &s.people, j.starters[1])] };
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
