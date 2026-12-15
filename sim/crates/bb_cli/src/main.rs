//! `sim-cli`: the headless lab (PLAN §13.3).

mod arch_lab;
mod cage_lab;
mod game_lab;
mod league_lab;
mod pa_lab;
mod pitch_lab;
mod sens_lab;
mod stats_lab;
#[cfg(feature = "rerun")]
mod rr;

use clap::{Parser, Subcommand};

#[derive(Parser)]
#[command(name = "sim-cli", version, about = "3D Baseball simulation lab")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Subcommand)]
enum Cmd {
    /// Throw pitches with execution noise and print Statcast-style telemetry.
    Pitch(pitch_lab::PitchArgs),
    /// Tunneling: pair a fastball with a second pitch that matches it at the tunnel point.
    Tunnel(pitch_lab::TunnelArgs),
    /// Print the arsenal templates' nominal shapes and movement for a pitcher.
    Arsenal(pitch_lab::ArsenalArgs),
    /// Contact map: placement deviation → exit velocity, launch angle, spray, spin (M2).
    CageMap(cage_lab::MapArgs),
    /// Noisy pitches against noisy swings with perfect perception (M2).
    Cage(cage_lab::CageArgs),
    /// Plate appearances with perception and decisions: B1 rates (M3).
    Pa(pa_lab::PaArgs),
    /// One-attribute sweeps with common random numbers; checks directions (M3).
    Sensitivity(sens_lab::SensArgs),
    /// B1 profiles of batter and pitcher archetypes (M3).
    Archetypes(arch_lab::ArchArgs),
    /// One full game, AI vs AI, printed as a linescore (M4 walking skeleton).
    Game(game_lab::GameArgs),
    /// Many games in parallel: run environment and rule warnings (M4 walking skeleton).
    Games(game_lab::GamesArgs),
    /// The league layer: startup history, rosters, schedule (league-spec; M7).
    League(league_lab::LeagueArgs),
    /// Statistics viewers: box score, leaders, club tables, the league page, a player's career.
    Stats(stats_lab::StatsArgs),
}

fn main() {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Pitch(a) => pitch_lab::pitch(a),
        Cmd::Tunnel(a) => pitch_lab::tunnel(a),
        Cmd::Arsenal(a) => pitch_lab::arsenal(a),
        Cmd::CageMap(a) => cage_lab::map(a),
        Cmd::Cage(a) => cage_lab::cage(a),
        Cmd::Pa(a) => pa_lab::pa(a),
        Cmd::Sensitivity(a) => sens_lab::sensitivity(a),
        Cmd::Archetypes(a) => arch_lab::run(a),
        Cmd::Game(a) => game_lab::game(a),
        Cmd::Games(a) => game_lab::games(a),
        Cmd::League(a) => league_lab::run(a),
        Cmd::Stats(a) => stats_lab::run(a),
    }
}
