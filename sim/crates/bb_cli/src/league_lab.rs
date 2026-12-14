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
