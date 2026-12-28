//! `sim-cli stats`: the statistics viewers (docs/stats-engine-spec.md §7). Each prints what
//! one query of the league's statistics returns; the Unreal screens (league-spec B9) will ask
//! the same queries.

use bb_league::save::Save;
use bb_league::season::League;
use bb_league::statbook::{self, Book, CareerRow, Kind, Level, MLB_REFERENCE, POSITION_CODES, STATS, split_name};
use bb_stats::game::GameBook;
use bb_stats::line::{BatLine, PitLine};
use bb_stats::rates;
use clap::{Args, Subcommand, ValueEnum};
use std::fmt::Write as _;
use std::path::PathBuf;

#[derive(Args)]
pub struct StatsArgs {
    #[command(subcommand)]
    cmd: StatsCmd,
}

#[derive(Subcommand)]
enum StatsCmd {
    /// One game's box score with every player's line: a league game from a save, or a
    /// stand-alone game from a seed (with --plays: the game in progress after that many pitches).
    Box(BoxArgs),
    /// The games of a season, with their ids (for `stats box`).
    Games(GamesArgs),
    /// The season's leaders in one or more statistics.
    Leaders(LeadersArgs),
    /// Every club's batting and pitching.
    Team(TableArgs),
    /// The league page: totals, rates, the league's own constants, and recent MLB beside them.
    League(TableArgs),
    /// A player's career page: every season at every level, career totals, splits.
    Player(PlayerArgs),
    /// How the statistics move the clubs' valuations: each player's results against his grades.
    Value(ValueArgs),
}

#[derive(Clone, Copy, ValueEnum)]
enum LevelArg {
    Big,
    Post,
    Farm,
}

impl LevelArg {
    fn level(self) -> Level {
        match self {
            LevelArg::Big => Level::Big,
            LevelArg::Post => Level::Post,
            LevelArg::Farm => Level::Farm,
        }
    }
}

#[derive(Args)]
pub struct BoxArgs {
    /// A league save.
    #[arg(long)]
    file: Option<PathBuf>,
    /// The season of the game (default: the season in progress).
    #[arg(long)]
    season: Option<i32>,
    /// The game's id (see `stats games`).
    #[arg(long)]
    game: Option<u32>,
    /// Without a save: play the stand-alone game of this seed.
    #[arg(long)]
    seed: Option<u64>,
    /// With --seed: stop after this many pitches and show the game in progress.
    #[arg(long)]
    plays: Option<u32>,
}

#[derive(Args)]
pub struct GamesArgs {
    #[arg(long)]
    file: PathBuf,
    #[arg(long)]
    season: Option<i32>,
    /// Only this club's games (its number).
    #[arg(long)]
    team: Option<u16>,
}

#[derive(Args)]
pub struct LeadersArgs {
    #[arg(long)]
    file: PathBuf,
    #[arg(long)]
    season: Option<i32>,
    #[arg(long, value_enum, default_value = "big")]
    level: LevelArg,
    /// Statistics by key, with commas ("hr,avg,era"); "list" prints every key.
    #[arg(long, default_value = "avg,hr,rbi,ops,wrc+,war,sb,w,k,era,fip,whip,pwar,range")]
    stat: String,
    #[arg(long, default_value_t = 5)]
    top: usize,
    /// Rank everyone, also players short of a qualifying season.
    #[arg(long)]
    all: bool,
}

#[derive(Args)]
pub struct TableArgs {
    #[arg(long)]
    file: PathBuf,
    #[arg(long)]
    season: Option<i32>,
    #[arg(long, value_enum, default_value = "big")]
    level: LevelArg,
}

#[derive(Args)]
pub struct PlayerArgs {
    #[arg(long)]
    file: PathBuf,
    /// The player's id.
    #[arg(long)]
    id: Option<u32>,
    /// Or part of his name.
    #[arg(long)]
    name: Option<String>,
    /// The season whose splits are shown (default: the season in progress).
    #[arg(long)]
    season: Option<i32>,
}

#[derive(Args)]
pub struct ValueArgs {
    #[arg(long)]
    file: PathBuf,
    #[arg(long, default_value_t = 12)]
    top: usize,
}

pub fn run(a: StatsArgs) {
    match a.cmd {
        StatsCmd::Box(x) => game_box(x),
        StatsCmd::Games(x) => games(x),
        StatsCmd::Leaders(x) => leaders(x),
        StatsCmd::Team(x) => with_league(&x.file, |_, l| print!("{}", team_text(l, x.season.unwrap_or(l.season), x.level.level()))),
        StatsCmd::League(x) => with_league(&x.file, |_, l| print!("{}", league_text(l, x.season.unwrap_or(l.season), x.level.level()))),
        StatsCmd::Player(x) => player(x),
        StatsCmd::Value(x) => with_league(&x.file, |_, l| print!("{}", value_text(l, x.top))),
    }
}

fn with_league(file: &std::path::Path, f: impl FnOnce(&Save, &League)) {
    match Save::open(file) {
        Ok((save, l)) => f(&save, &l),
        Err(e) => println!("{e}"),
    }
}

fn avg3(x: f64) -> String {
    let s = format!("{x:.3}");
    s.strip_prefix('0').map_or(s.clone(), |t| t.to_string())
}

/// A box score: the line score, then every batter's, pitcher's and fielder's line.
pub fn box_text(g: &GameBook, b: &bb_stats::BoxScore) -> String {
    let mut out = String::new();
    let name = |side: usize| if g.sides[side].team.is_empty() { ["Away", "Home"][side].to_string() } else { g.sides[side].team.clone() };
    if g.finished {
        let _ = writeln!(out, "{} {}, {} {} ({} innings)", name(0), g.sides[0].runs, name(1), g.sides[1].runs, g.innings);
    } else {
        let on: Vec<&str> = (0..3).filter(|i| g.bases & (1 << i) != 0).map(|i| ["first", "second", "third"][i]).collect();
        let _ = writeln!(out, "{} {}, {} {} (in progress: inning {}, the {} are batting, {} out, {})", name(0), g.sides[0].runs, name(1), g.sides[1].runs, g.innings.max(1), name(g.batting), g.outs, if on.is_empty() { "bases empty".to_string() } else { format!("on {}", on.join(" and ")) });
    }
    let innings = b.linescore[0].len().max(b.linescore[1].len());
    let _ = writeln!(out, "\n{:<24}{}{:>5}{:>4}{:>5}", "", (1..=innings).map(|i| format!("{i:>3}")).collect::<String>(), "R", "H", "LOB");
    for side in 0..2 {
        let cells: String = (0..innings).map(|i| b.linescore[side].get(i).map_or("  x".to_string(), |r| format!("{r:>3}"))).collect();
        let _ = writeln!(out, "{:<24}{cells}{:>5}{:>4}{:>5}", name(side), b.teams[side].runs, b.teams[side].h, b.teams[side].left_on_base);
    }
    for side in 0..2 {
        let _ = writeln!(
            out,
            "\n{} batting\n{:<24}{:>4}{:>3}{:>3}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>5}",
            name(side),
            "",
            "AB",
            "R",
            "H",
            "2B",
            "3B",
            "HR",
            "RBI",
            "BB",
            "SO",
            "SB",
            "CS",
            "FC",
            "Pit"
        );
        let row = |label: String, l: &BatLine| {
            format!(
                "{:<24}{:>4}{:>3}{:>3}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>4}{:>5}",
                label,
                l.ab,
                l.r,
                l.h,
                l.d2,
                l.d3,
                l.hr,
                l.rbi,
                l.bb,
                l.k,
                l.sb,
                l.cs,
                l.fc,
                l.pitches
            )
        };
        for x in &g.sides[side].batters {
            let _ = writeln!(out, "{}", row(format!("{} {} {}", x.who.batting_order, if x.who.family.is_empty() { &x.who.name } else { &x.who.family }, x.who.position_code()), &x.lines[0]));
        }
        let _ = writeln!(out, "{}", row("Totals".to_string(), &g.sides[side].batting_total()));
    }
    for side in 0..2 {
        let _ = writeln!(out, "\n{} pitching\n{:<24}{:>6}{:>4}{:>3}{:>4}{:>4}{:>4}{:>4}{:>4}{:>9}{:>7}", name(side), "", "IP", "H", "R", "ER", "BB", "SO", "HR", "BF", "Pit-Str", "FB mph");
        for x in &g.sides[side].pitchers {
            let l = &x.lines[0];
            let decision = if l.w > 0 { " (W)" } else if l.l > 0 { " (L)" } else { "" };
            let _ = writeln!(out, "{:<24}{:>6}{:>4}{:>3}{:>4}{:>4}{:>4}{:>4}{:>4}{:>9}{:>7.1}", format!("{}{decision}", if x.who.family.is_empty() { &x.who.name } else { &x.who.family }), rates::innings_text(l.outs), l.h, l.r, l.er, l.bb, l.k, l.hr, l.bf, format!("{}-{}", l.pitches, l.strikes), rates::fastball_mph(l));
        }
    }
    for side in 0..2 {
        let plays: Vec<String> = g.sides[side].fielders.iter().filter(|f| f.line.plays > 0).map(|f| format!("{} {} {}", f.who.position_code(), if f.who.family.is_empty() { &f.who.name } else { &f.who.family }, f.line.plays)).collect();
        let bip = g.sides[side].fielders.first().map_or(0, |f| f.line.bip);
        let _ = writeln!(out, "\n{} fielding: {} balls in play; plays made: {}", name(side), bip, if plays.is_empty() { "none".to_string() } else { plays.join(", ") });
        let (book, teams) = (&g.sides[side].fielders, &b.teams[side]);
        let errors: Vec<String> = book
            .iter()
            .filter(|f| f.line.errors > 0)
            .map(|f| {
                format!(
                    "{} {} {}",
                    f.who.position_code(),
                    if f.who.family.is_empty() {
                        &f.who.name
                    } else {
                        &f.who.family
                    },
                    f.line.errors
                )
            })
            .collect();
        if teams.errors > 0 {
            let _ = writeln!(out, "Errors: {}", errors.join(", "));
        }
    }
    out
}

fn game_box(a: BoxArgs) {
    let log = match (&a.file, a.seed) {
        (Some(file), _) => {
            let Some(game) = a.game else { return println!("give the game's id with --game (see `stats games`)") };
            match Save::open(file).and_then(|(save, l)| save.game_log(a.season.unwrap_or(l.season), game)) {
                Ok(Some(log)) => log,
                Ok(None) => return println!("no game {game} in that season"),
                Err(e) => return println!("{e}"),
            }
        }
        (None, Some(seed)) => match a.plays {
            None => bb_game::game::simulate_game(seed).log,
            Some(plays) => {
                let mut game = bb_game::game::Game::new(seed, false);
                let mut n = 0;
                while n < plays && !game.finished() && game.step_pitch().is_some() {
                    n += 1;
                }
                game.log_through(n)
            }
        },
        (None, None) => return println!("give a save with --file and --game, or a stand-alone game with --seed"),
    };
    match (bb_stats::game::game_book(&log), bb_stats::box_score(&log)) {
        (Ok(g), Ok(b)) => print!("{}", box_text(&g, &b)),
        (Err(e), _) | (_, Err(e)) => println!("the log does not read: {e:?}"),
    }
}

fn games(a: GamesArgs) {
    with_league(&a.file, |save, l| match save.game_rows(a.season.unwrap_or(l.season), a.team) {
        Ok(rows) => {
            println!("{:>9} {:>4}  game", "id", "day");
            for g in rows {
                let kind = if bb_league::schedule::is_farm(g.game_id) { " (farm)" } else if g.playoff { " (playoff)" } else { "" };
                println!("{:>9} {:>4}  {} {} at {} {}{kind}", g.game_id, g.day, l.teams[g.away as usize].abbr, g.runs[0], l.teams[g.home as usize].abbr, g.runs[1]);
            }
        }
        Err(e) => println!("{e}"),
    });
}

/// The leaders in each of `keys`.
pub fn leaders_text(l: &League, season: i32, level: Level, keys: &[&str], top: usize, everyone: bool) -> String {
    let mut out = format!("Season {season}, {}: leaders\n", level.name());
    for key in keys {
        let Some(def) = statbook::stat_def(key) else {
            let _ = writeln!(out, "\nno statistic \"{key}\" (try --stat list)");
            continue;
        };
        let Some(rows) = l.stat_leaders(season, level, key, top, everyone) else {
            let _ = writeln!(out, "\nno statistics for season {season}");
            break;
        };
        let _ = writeln!(out, "\n{}{}", def.title, if def.rate && !everyone { " (qualified)" } else { "" });
        for r in rows {
            // Innings are thirds, as a box score prints them: 7.1 is seven innings and one out.
            if matches!(def.key, "ip" | "inn") {
                let _ = writeln!(out, "  {:<24} {:<8} {:>8}", r.name, r.team, rates::innings_text((r.value * 3.0).round() as u32));
            } else {
                let _ = writeln!(out, "  {:<24} {:<8} {:>8.*}", r.name, r.team, def.digits, r.value);
            }
        }
    }
    out
}

fn leaders(a: LeadersArgs) {
    if a.stat == "list" {
        for s in STATS {
            println!("{:<8} {}{}", s.key, s.title, match s.kind {
                Kind::Bat => "",
                Kind::Pit => " [pitching]",
                Kind::Fld => " [fielding]",
            });
        }
        return;
    }
    with_league(&a.file, |_, l| {
        let keys: Vec<&str> = a.stat.split(',').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
        print!("{}", leaders_text(l, a.season.unwrap_or(l.season), a.level.level(), &keys, a.top, a.all));
    });
}

/// Every club's batting and pitching.
pub fn team_text(l: &League, season: i32, level: Level) -> String {
    let (Some(rows), Some(yard)) = (l.stat_teams(season, level), l.yardstick(season, level)) else {
        return format!("no statistics for season {season}\n");
    };
    let c = &yard.league;
    let mut out = format!("Season {season}, {}: club batting\n", level.name());
    let _ = writeln!(
        out,
        "{:<26}{:>4}{:>6}{:>6}{:>5}{:>5}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}",
        "",
        "G",
        "R",
        "H",
        "HR",
        "SB",
        "BB",
        "SO",
        "AVG",
        "OBP",
        "SLG",
        "OPS",
        "wOBA",
        "wRC+",
        "XBT%",
        "OOB"
    );
    for r in &rows {
        let b = &r.bat;
        let _ = writeln!(
            out,
            "{:<26}{:>4}{:>6}{:>6}{:>5}{:>5}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6.0}{:>6.0}{:>6}",
            r.name,
            r.games,
            b.r,
            b.h,
            b.hr,
            b.sb,
            b.bb,
            b.k,
            avg3(rates::avg(b)),
            avg3(rates::obp(b)),
            avg3(rates::slg(b)),
            avg3(rates::ops(b)),
            avg3(rates::woba(b, c)),
            rates::wrc_plus(b, &yard.club(r.team)),
            rates::xbt_pct(b),
            b.outs_on_bases
        );
    }
    let _ = writeln!(out, "\nClub pitching and fielding\n{:<26}{:>8}{:>6}{:>6}{:>5}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}{:>6}", "", "IP", "R", "ER", "HR", "BB", "SO", "ERA", "FIP", "WHIP", "K/9", "BB/9", "oAVG", "DER");
    for r in &rows {
        let p = &r.pit;
        let _ = writeln!(
            out,
            "{:<26}{:>8}{:>6}{:>6}{:>5}{:>6}{:>6}{:>6.2}{:>6.2}{:>6.2}{:>6.1}{:>6.1}{:>6}{:>6}",
            r.name,
            rates::innings_text(p.outs),
            p.r,
            p.er,
            p.hr,
            p.bb,
            p.k,
            rates::era(p),
            rates::fip(p, c),
            rates::whip(p),
            rates::per9(p.k, p),
            rates::per9(p.bb, p),
            avg3(rates::opp_avg(p)),
            avg3(r.der)
        );
    }
    let _ = writeln!(
        out,
        "\nParks: scoring against an average park, 100. As played, and the best estimate that the adjusted statistics use\n{:<26}{:>6}{:>9}{:>9}{:>9}{:>9}",
        "", "G", "runs", "estimate", "HR", "estimate"
    );
    for r in &rows {
        if let Some(p) = yard.parks.get(&r.team) {
            let [runs, runs_kept, homers, homers_kept] =
                [p.raw_runs, p.runs, p.raw_homers, p.homers].map(|f| 100.0 * f);
            let _ = writeln!(
                out,
                "{:<26}{:>6}{runs:>9.0}{runs_kept:>9.0}{homers:>9.0}{homers_kept:>9.0}",
                r.name, p.games
            );
        }
    }
    out
}

/// The league page.
pub fn league_text(l: &League, season: i32, level: Level) -> String {
    let Some(o) = l.stat_overview(season, level) else { return format!("no statistics for season {season}\n") };
    let c = &o.constants;
    let mut out = format!("Season {season}, {}: {} games\n\n", level.name(), o.games);
    let (errors, fielding) = o.fielding.unwrap_or((f64::NAN, f64::NAN));
    let ours = [
        o.runs_per_team_game,
        c.avg,
        c.obp,
        c.slg,
        o.k_pct,
        o.bb_pct,
        o.babip,
        o.hr_per_team_game,
        c.era,
        errors,
        fielding,
        o.running.0,
        o.running.1,
    ];
    let _ = writeln!(out, "{:<32}{:>9}{:>12}", "", "league", "recent MLB");
    for ((name, mlb), ours) in MLB_REFERENCE.iter().zip(ours) {
        let digits = if *mlb < 1.0 {
            3
        } else if *mlb < 10.0 {
            2
        } else {
            1
        };
        // A season from before the log named who made each out has no errors to show.
        let ours = if ours.is_nan() {
            "-".to_string()
        } else {
            format!("{ours:.digits$}")
        };
        let _ = writeln!(out, "{name:<32}{ours:>9}{mlb:>12.digits$}");
    }
    let _ = writeln!(
        out,
        "{:<32}{:>9.2}\n{:<32}{:>9.2}\n{:<32}{:>9}",
        "WHIP",
        o.whip,
        "stolen bases a team a game",
        o.sb_per_team_game,
        "balls in play made outs",
        avg3(o.der)
    );
    let _ = writeln!(
        out,
        "\nThe league's own constants (stats-engine-spec §4), from its {} plate appearances:",
        c.bat.pa
    );
    let _ = writeln!(
        out,
        "  runs a plate appearance {:.4}, runs an out {:.4}, runs a win {:.2}",
        c.r_pa, c.r_out, c.rpw
    );
    let _ = writeln!(
        out,
        "  run value: out {:+.3}, walk {:+.3}, hit batter {:+.3}, single {:+.3}, double {:+.3}, triple {:+.3}, home run {:+.3}, stolen base {:+.3}, caught stealing {:+.3}",
        c.lw[0], c.lw[1], c.lw[2], c.lw[3], c.lw[4], c.lw[5], c.lw[6], c.lw[7], c.lw[8]
    );
    let _ = writeln!(
        out,
        "  wOBA weights: walk {:.3}, hit batter {:.3}, single {:.3}, double {:.3}, triple {:.3}, home run {:.3}; scale {:.3}; league wOBA {}",
        c.woba_w[1],
        c.woba_w[2],
        c.woba_w[3],
        c.woba_w[4],
        c.woba_w[5],
        c.woba_w[6],
        c.woba_scale,
        avg3(c.woba)
    );
    let _ = writeln!(
        out,
        "  FIP constant {:.2}; a play on a ball in play {:.3} runs; replacement level {:.1} runs for 600 plate appearances, {:.1} runs for 200 innings",
        c.fip_c,
        c.play_runs,
        600.0 * c.repl_pa,
        600.0 * c.repl_out
    );
    let _ = writeln!(
        out,
        "  run expectancy (bases: empty, 1st, 2nd, 1st+2nd, 3rd, 1st+3rd, 2nd+3rd, loaded)"
    );
    for outs in 0..3 {
        let _ = writeln!(out, "    {outs} out: {}", (0..8).map(|b| format!("{:.2}", c.re[outs * 8 + b])).collect::<Vec<_>>().join("  "));
    }
    out
}

fn bat_row(label: &str, b: &BatLine, fld_war: Option<f64>, adj: &statbook::Adjusted) -> String {
    format!(
        "{:<18}{:>4}{:>5}{:>5}{:>4}{:>5}{:>4}{:>4}{:>4}{:>5}{:>4}{:>5}{:>4}{:>6}{:>6}{:>6}{:>6}{:>5.0}{:>5.0}{}",
        label,
        b.g,
        b.pa,
        b.ab,
        b.r,
        b.h,
        b.d2,
        b.d3,
        b.hr,
        b.rbi,
        b.bb,
        b.k,
        b.sb,
        avg3(rates::avg(b)),
        avg3(rates::obp(b)),
        avg3(rates::slg(b)),
        avg3(rates::ops(b)),
        adj.ops_plus,
        adj.wrc_plus,
        fld_war.map_or(String::new(), |w| format!("{w:>6.1}"))
    )
}

const BAT_HEAD: &str = "   G   PA   AB   R    H  2B  3B  HR  RBI  BB   SO  SB   AVG   OBP   SLG   OPS OPS+ wRC+";

fn pit_row(label: &str, p: &PitLine, war: Option<f64>, adj: &statbook::Adjusted) -> String {
    format!(
        "{:<18}{:>4}{:>4}{:>4}{:>4}{:>8}{:>5}{:>5}{:>5}{:>4}{:>5}{:>5}{:>6.2}{:>6.2}{:>5.0}{:>6.2}{:>5.1}{:>5.1}{}",
        label,
        p.w,
        p.l,
        p.g,
        p.gs,
        rates::innings_text(p.outs),
        p.h,
        p.r,
        p.er,
        p.hr,
        p.bb,
        p.k,
        rates::era(p),
        adj.fip,
        adj.era_plus,
        rates::whip(p),
        rates::per9(p.k, p),
        rates::per9(p.bb, p),
        war.map_or(String::new(), |w| format!("{w:>6.1}"))
    )
}

const PIT_HEAD: &str = "   W   L   G  GS      IP    H    R   ER  HR   BB   SO   ERA   FIP ERA+  WHIP  K/9 BB/9";

/// A player's career page. `splits`: the book whose splits are shown, and its season.
pub fn player_text(l: &League, id: u32, splits: Option<(i32, &Book)>) -> String {
    let page = l.stat_player(id);
    let mut out = String::new();
    let person = l.people.get(&id);
    let club = l.clubs.iter().position(|c| c.contains(&id)).map(|t| l.teams[t].name());
    let _ = writeln!(
        out,
        "{} (player {}){}{}{}",
        page.name,
        id,
        page.role.map_or(String::new(), |r| format!(", {}", r.code())),
        person.map_or(", no longer in the league".to_string(), |p| format!(", age {}, bats {:?}, throws {:?}", p.player.age(l.season), p.player.bats, p.player.throws)),
        club.map_or(String::new(), |c| format!(", {c}"))
    );
    if page.rows.is_empty() {
        let _ = writeln!(out, "He has not played a game.");
        return out;
    }
    let label = |r: &CareerRow| format!("{:>3} {:>2} {:<5}", r.season, r.age.map_or("-".to_string(), |a| a.to_string()), r.team.map_or(statbook::clubs_label(r.clubs), |t| l.teams.get(t as usize).map_or("-".to_string(), |x| x.abbr.clone())));
    for level in Level::ALL {
        let rows: Vec<&CareerRow> = page.rows.iter().filter(|r| r.level == level).collect();
        let total = page.career.iter().find(|r| r.level == level);
        if rows.is_empty() {
            continue;
        }
        // A career line is for more than one season (a season with two clubs has three rows
        // and is still one season: its own combined row is the total).
        let seasons = rows.iter().map(|r| r.season).collect::<std::collections::BTreeSet<_>>().len();
        if rows.iter().any(|r| r.bat.pa > 0) {
            let _ = writeln!(out, "\nBatting, {}\n{:<18}{BAT_HEAD}   WAR", level.name(), "Sea Age Club");
            for r in rows.iter().filter(|r| r.bat.pa > 0) {
                let _ = writeln!(out, "{}", bat_row(&label(r), &r.bat, Some(r.war.war), &r.adjusted));
            }
            if let Some(t) = total.filter(|_| seasons > 1) {
                let _ = writeln!(out, "{}", bat_row("career", &t.bat, Some(t.war.war), &t.adjusted));
            }
            if let Some(t) = total {
                let w = &t.war;
                let _ = writeln!(out, "  wins above replacement, career: {:.1} = (batting {:+.1} + running {:+.1} + fielding {:+.1} + position {:+.1} + league {:+.1} + replacement {:+.1} runs) / runs a win", w.war, w.batting, w.running, w.fielding, w.position, w.league, w.replacement);
            }
        }
        if rows.iter().any(|r| r.pit.bf > 0) {
            let _ = writeln!(out, "\nPitching, {}\n{:<18}{PIT_HEAD}   WAR", level.name(), "Sea Age Club");
            for r in rows.iter().filter(|r| r.pit.bf > 0) {
                let _ = writeln!(out, "{}", pit_row(&label(r), &r.pit, Some(r.pitching_war), &r.adjusted));
            }
            if let Some(t) = total.filter(|_| seasons > 1) {
                let _ = writeln!(out, "{}", pit_row("career", &t.pit, Some(t.pitching_war), &t.adjusted));
            }
        }
        if rows.iter().any(|r| !r.fld.is_empty()) {
            let _ = writeln!(
                out,
                "\nFielding, {}\n{:<18}{:>4}{:>5}{:>8}{:>6}{:>6}{:>7}{:>5}{:>5}{:>4}",
                level.name(),
                "Sea Age Club",
                "Pos",
                "G",
                "Inn",
                "BIP",
                "Plays",
                "Range",
                "PO",
                "A",
                "E"
            );
            for r in rows.iter().filter(|r| {
                r.team.is_some() || rows.iter().filter(|x| x.season == r.season).count() == 1
            }) {
                for (pos, f) in &r.fld {
                    let [po, a, e] = [f.putouts, f.assists, f.errors].map(|n| {
                        if r.constants.credited {
                            n.to_string()
                        } else {
                            "-".to_string()
                        }
                    });
                    let _ = writeln!(
                        out,
                        "{:<18}{:>4}{:>5}{:>8}{:>6}{:>6}{:>7.1}{po:>5}{a:>5}{e:>4}",
                        label(r),
                        POSITION_CODES[(*pos as usize).min(10)],
                        f.g,
                        rates::innings_text(f.outs),
                        f.bip,
                        f.plays,
                        rates::range_runs(f, *pos, &r.constants)
                    );
                }
            }
        }
    }
    if let Some((season, book)) = splits {
        let c = book.constants();
        let rows: Vec<(u8, BatLine, PitLine)> = (1..statbook::SPLIT_COUNT).map(|s| (s, book.player_bat_split(id, s), book.player_pit_split(id, s))).filter(|(_, b, p)| !b.is_zero() || !p.is_zero()).collect();
        if rows.iter().any(|(_, b, _)| b.pa > 0) {
            let _ = writeln!(out, "\nBatting splits, season {season}\n{:<28}{:>5}{:>5}{:>5}{:>4}{:>4}{:>5}{:>6}{:>6}{:>6}{:>6}", "", "PA", "AB", "H", "HR", "BB", "SO", "AVG", "OBP", "SLG", "wOBA");
            for (s, b, _) in rows.iter().filter(|(_, b, _)| b.pa > 0) {
                let _ = writeln!(out, "{:<28}{:>5}{:>5}{:>5}{:>4}{:>4}{:>5}{:>6}{:>6}{:>6}{:>6}", split_name(*s), b.pa, b.ab, b.h, b.hr, b.bb, b.k, avg3(rates::avg(b)), avg3(rates::obp(b)), avg3(rates::slg(b)), avg3(rates::woba(b, &c)));
            }
        }
        if rows.iter().any(|(_, _, p)| p.bf > 0) {
            let _ = writeln!(out, "\nPitching splits, season {season}\n{:<28}{:>5}{:>5}{:>4}{:>4}{:>5}{:>6}{:>7}{:>7}", "", "BF", "H", "HR", "BB", "SO", "oAVG", "K%", "BB%");
            for (s, _, p) in rows.iter().filter(|(_, _, p)| p.bf > 0) {
                let _ = writeln!(out, "{:<28}{:>5}{:>5}{:>4}{:>4}{:>5}{:>6}{:>7.1}{:>7.1}", split_name(*s), p.bf, p.h, p.hr, p.bb, p.k, avg3(rates::opp_avg(p)), bat_or_pit_pct(p.k, p.bf), bat_or_pit_pct(p.bb, p.bf));
            }
        }
        let card = l.stat_platoon(id);
        if season == l.season && card.vs_left.0 + card.vs_right.0 > 0 {
            let _ = writeln!(out, "\nFor a manager (nothing uses it yet): wOBA against left-handers {} in {} PA (counted as {}), against right-handers {} in {} PA (counted as {}); league {}", avg3(card.vs_left.1), card.vs_left.0, avg3(card.vs_left.2), avg3(card.vs_right.1), card.vs_right.0, avg3(card.vs_right.2), avg3(card.league));
        }
    }
    out
}

fn bat_or_pit_pct(a: u32, b: u32) -> f64 {
    if b == 0 { 0.0 } else { 100.0 * a as f64 / b as f64 }
}

fn player(a: PlayerArgs) {
    with_league(&a.file, |save, l| {
        let id = match (a.id, &a.name) {
            (Some(id), _) => id,
            (None, Some(text)) => {
                let want = text.to_lowercase();
                let mut found: Vec<(u32, String)> = l.people.values().map(|p| (p.player.id, p.player.full_name())).chain(l.alumni.iter().map(|(id, x)| (*id, x.name.clone()))).filter(|(_, n)| n.to_lowercase().contains(&want)).collect();
                found.sort();
                match found.len() {
                    0 => return println!("no player's name has \"{text}\""),
                    1 => found[0].0,
                    _ => {
                        println!("{} players match; give one with --id:", found.len());
                        return found.iter().take(30).for_each(|(id, n)| println!("  {id:>6} {n}"));
                    }
                }
            }
            (None, None) => return println!("give a player with --id or --name"),
        };
        let season = a.season.unwrap_or(l.season);
        // A finished season's splits are kept in the save only.
        let stored = if season == l.season { None } else { save.stat_book(season, Level::Big).ok().flatten() };
        let book = if season == l.season { Some(&l.book.now[Level::Big as usize]) } else { stored.as_ref() };
        print!("{}", player_text(l, id, book.map(|b| (season, b))));
    });
}

/// How the statistics move the clubs' valuations (spec §8.2).
pub fn value_text(l: &League, top: usize) -> String {
    let cfg = statbook::EvidenceConfig::default();
    let model = l.stat_model();
    let lens = l.lens();
    let mut rows: Vec<(statbook::EvidenceRow, f64, f64)> = l
        .stat_evidence(&cfg)
        .into_iter()
        .map(|r| {
            let v = lens.view(bb_league::scout::PUBLIC, r.player);
            (r, model.stat_weight(&v), model.stat_adjust(&v))
        })
        .collect();
    rows.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.player.cmp(&b.0.player)));
    let mut out = format!(
        "Results against grades: big-league play of the last three seasons through season {} (fog {})\n",
        l.season,
        if l.fog.on { "on" } else { "off" }
    );
    let _ = writeln!(
        out,
        "A club adds weight x difference to a player's Value (at most {:.0} runs). The weight is what the club's scouts and his grades do not tell about him against that and the luck in his sample.\n",
        cfg.cap
    );
    let _ = writeln!(
        out,
        "{:<24}{:>5}{:>8}{:>10}{:>10}{:>12}{:>9}{:>12}",
        "", "role", "sample", "played", "promised", "difference", "weight", "public adj."
    );
    let line = |(r, weight, adjust): &(statbook::EvidenceRow, f64, f64)| {
        let p = &l.people[&r.player].player;
        let per = if p.role.is_pitcher() { cfg.full_outs } else { cfg.full_pa };
        format!("{:<24}{:>5}{:>8.0}{:>+10.1}{:>+10.1}{:>+12.1}{:>8.1}%{:>+12.2}", p.full_name(), p.role.code(), r.sample, r.played * per, r.promised * per, r.residual, 100.0 * weight, adjust)
    };
    for r in rows.iter().take(top) {
        let _ = writeln!(out, "{}", line(r));
    }
    if rows.len() > 2 * top {
        let _ = writeln!(out, "  ...");
    }
    for r in rows.iter().skip(top.max(rows.len().saturating_sub(top))) {
        let _ = writeln!(out, "{}", line(r));
    }
    let _ = writeln!(out, "\nsample: plate appearances or outs, older seasons counted for less. played, promised: runs above the average of his role for a full season (650 plate appearances or 200 innings). difference: Value runs a season, against the public view. weight, public adj.: for the public view, which sets the asking prices. A club takes the difference from its own scouts' reading of him and has its own weight.");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The viewers on a small league with games: each prints its table from the league's
    /// statistics, and the numbers in the text are the league's.
    #[test]
    fn the_viewers_print_the_leagues_statistics() {
        let mut l = League::new(3, 2, 4).unwrap();
        while l.play_day(4).unwrap() {}
        let (season, level) = (l.season, Level::Big);
        let book = &l.book.now[0];
        let leaders = leaders_text(&l, season, level, &["hr", "era", "nope"], 3, true);
        let top = l.stat_leaders(season, level, "hr", 1, true).unwrap();
        assert!(leaders.contains("home runs") && leaders.contains(&top[0].name) && leaders.contains("no statistic \"nope\""), "{leaders}");
        let teams = team_text(&l, season, level);
        assert!(teams.contains(&l.teams[0].name()) && teams.contains("club batting") && teams.contains("WHIP"), "{teams}");
        let page = league_text(&l, season, level);
        assert!(page.contains("recent MLB") && page.contains("run expectancy") && page.contains(&format!("{} games", book.games)), "{page}");
        assert!(!page.contains("NaN"), "{page}");
        let hitter = l.lineups[0].order[0];
        let text = player_text(&l, hitter, Some((season, book)));
        assert!(text.contains(&l.name_of(hitter)) && text.contains("Batting, regular season") && text.contains("Batting splits") && text.contains("Fielding, regular season"), "{text}");
        let pitcher = l.lineups[0].rotation[0];
        let text = player_text(&l, pitcher, Some((season, book)));
        assert!(text.contains("Pitching, regular season") && text.contains("Pitching splits"), "{text}");
        assert!(player_text(&l, l.clubs[0].iter().copied().find(|id| book.clubs_of(*id).is_empty() && l.book.now[2].clubs_of(*id).is_empty()).unwrap(), None).contains("has not played"));
        assert!(value_text(&l, 3).contains("Results against grades"));
        // Innings print in thirds, as a box score does: 22 outs is 7.1, not 7.3.
        let ip = l.stat_leaders(season, level, "ip", 1, true).unwrap();
        let outs = book.player_pit(ip[0].player).outs;
        let text = leaders_text(&l, season, level, &["ip", "inn"], 1, true);
        assert!(text.contains(&format!(" {}\n", rates::innings_text(outs))) && text.lines().filter(|x| x.starts_with("  ")).all(|x| matches!(x.rsplit('.').next(), Some("0" | "1" | "2"))), "{text}");
        // A player who changed clubs in his only season: a row for each club and one for the
        // season ("2TM"), and no career row that says the same again.
        let mut traded = l.clone();
        let line = book.bat[&(hitter, 0)];
        traded.book.now[0].bat.insert((hitter, 1), line);
        let text = player_text(&traded, hitter, None);
        assert!(text.contains(" 2TM ") && !text.contains("\ncareer") && text.lines().filter(|x| x.contains(&format!("{:>4}{:>5}", line.g, line.pa))).count() == 2, "{text}");
        assert!(leaders_text(&traded, season, level, &["pa"], 1, true).contains("2TM"));
        // A box score of a stand-alone game, finished and in progress.
        let log = bb_game::game::simulate_game(5).log;
        let (g, b) = (bb_stats::game::game_book(&log).unwrap(), bb_stats::box_score(&log).unwrap());
        let text = box_text(&g, &b);
        assert!(
            text.contains("batting")
                && text.contains(" FC")
                && text.contains("pitching")
                && text.contains("(W)")
                && text.contains("(L)")
                && text.contains("innings)"),
            "{text}"
        );
        // Retired player age: numeric when birth year is known, '-' when omitted.
        let mut retired = l.clone();
        let retired_id = 9_000_001;
        retired.book.now[0].bat.insert((retired_id, 0), line);
        retired.alumni.insert(
            retired_id,
            bb_league::honors::Alumnus {
                name: "Old Timer".to_string(),
                role: bb_league::role::Role::SS,
                last_season: season,
                birth_year: Some(season - 34),
            },
        );
        let known = player_text(&retired, retired_id, None);
        assert!(known.contains(&format!("{:>3} 34 ", season)), "{known}");
        retired.alumni.insert(
            retired_id,
            bb_league::honors::Alumnus {
                name: "Old Timer".to_string(),
                role: bb_league::role::Role::SS,
                last_season: season,
                birth_year: None,
            },
        );
        let unknown = player_text(&retired, retired_id, None);
        assert!(unknown.contains(&format!("{:>3}  - ", season)), "{unknown}");
        let mut game = bb_game::game::Game::new(5, false);
        (0..40).for_each(|_| drop(game.step_pitch()));
        let part = game.log_through(40);
        let text = box_text(&bb_stats::game::game_book(&part).unwrap(), &bb_stats::box_score(&part).unwrap());
        assert!(text.contains("in progress") && !text.contains("(W)"), "{text}");
        assert_eq!(avg3(0.3004), ".300");
        assert_eq!(avg3(1.0), "1.000");
    }
}
