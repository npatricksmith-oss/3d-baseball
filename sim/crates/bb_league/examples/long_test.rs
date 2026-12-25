//! The long all-computer league test's checker (2026-12-15; docs/calibration/2026-12-15-league-long-test.md).
//!
//! `cargo run --release -p bb_league --example long_test -- <save.bbl>`
//!
//! Opens a save read-only and reports the finished season in it: the league's rates against
//! MLB, pitcher use (pitchers a game, starter innings, saves), rest (starts on short rest,
//! relievers used days in a row), the standings spread, and the checks for the impossible:
//! box scores against season totals, players on two clubs, roster sizes, and so on.
//! After them comes one line for each finished season of the save.
//! It reads only; it changes nothing in the save.

use bb_league::role::Role;
use bb_league::save::Save;
use std::collections::{BTreeMap, BTreeSet};

fn main() {
    let path = std::env::args().nth(1).expect("usage: long_test <save.bbl>");
    let (save, l) = Save::open_read_only(std::path::Path::new(&path)).expect("open save");
    let mut problems: Vec<String> = Vec::new();
    let reg: Vec<_> = l.games.iter().filter(|g| !g.playoff).collect();
    let n_games = reg.len() as f64;
    println!("save {path}: season {} day {} ({} regular-season games, {} playoff games, {} farm games)", l.season, l.day, reg.len(), l.games.len() - reg.len(), l.farm.games.len());

    // League batting line from the season totals.
    let bat = l.stats.bat.values().fold(bb_league::season::BatStat::default(), |mut a, b| {
        a.pa += b.pa; a.ab += b.ab; a.h += b.h; a.doubles += b.doubles; a.triples += b.triples; a.hr += b.hr;
        a.runs += b.runs; a.rbi += b.rbi; a.bb += b.bb; a.k += b.k; a.hbp += b.hbp; a.sf += b.sf;
        a
    });
    let pit = l.stats.pit.values().fold(bb_league::season::PitchStat::default(), |mut a, p| {
        a.outs += p.outs; a.bf += p.bf; a.h += p.h; a.runs += p.runs; a.bb += p.bb; a.k += p.k; a.hr += p.hr; a.hbp += p.hbp; a.pitches += p.pitches; a.w += p.w; a.l += p.l;
        a
    });
    let tg = 2.0 * n_games;
    println!("\nLEAGUE (regular season, {} team-games)", tg);
    println!("  runs/team-game {:.2}  AVG {:.3}  OBP {:.3}  SLG {:.3}  OPS {:.3}", bat.runs as f64 / tg, bat.avg(), bat.obp(), bat.slg(), bat.ops());
    println!("  PA/team-game {:.1}  K% {:.1}  BB% {:.1}  HR/team-game {:.2}  H/team-game {:.2}  2B {:.2} 3B {:.3}", bat.pa as f64 / tg, 100.0 * bat.k as f64 / bat.pa as f64, 100.0 * bat.bb as f64 / bat.pa as f64, bat.hr as f64 / tg, bat.h as f64 / tg, bat.doubles as f64 / tg, bat.triples as f64 / tg);
    let ip = pit.outs as f64 / 3.0;
    println!("  RA9 {:.2}  K/9 {:.2}  BB/9 {:.2}  HR/9 {:.2}  H/9 {:.2}  pitches/PA {:.2}  IP/team-game {:.2}", 27.0 * pit.runs as f64 / pit.outs as f64, 9.0 * pit.k as f64 / ip, 9.0 * pit.bb as f64 / ip, 9.0 * pit.hr as f64 / ip, 9.0 * pit.h as f64 / ip, pit.pitches as f64 / pit.bf as f64, ip / tg);
    println!("  decisions: W {} L {} (games {})", pit.w, pit.l, reg.len());

    // Standings.
    let mut recs: Vec<(usize, u32, u32, u32, u32)> = l.records.iter().enumerate().map(|(i, r)| (i, r.w, r.l, r.rs, r.ra)).collect();
    recs.sort_by_key(|r| std::cmp::Reverse(r.1));
    println!("\nSTANDINGS best {} {}-{}  worst {} {}-{}", l.teams[recs[0].0].abbr, recs[0].1, recs[0].2, l.teams[recs[29.min(recs.len() - 1)].0].abbr, recs.last().unwrap().1, recs.last().unwrap().2);
    let pcts: Vec<f64> = recs.iter().map(|r| r.1 as f64 / (r.1 + r.2) as f64).collect();
    let mean = pcts.iter().sum::<f64>() / pcts.len() as f64;
    let sd = (pcts.iter().map(|p| (p - mean).powi(2)).sum::<f64>() / pcts.len() as f64).sqrt();
    println!("  win pct sd {:.3} (MLB ~0.060–0.070; pure luck over 162 games is {:.3}); 100+ wins: {}; 100+ losses: {}", sd, (0.25f64 / 162.0).sqrt(), recs.iter().filter(|r| r.1 >= 100).count(), recs.iter().filter(|r| r.2 >= 100).count());
    println!("  top 3: {}", recs.iter().take(3).map(|r| format!("{} {}-{} (RS {} RA {})", l.teams[r.0].abbr, r.1, r.2, r.3, r.4)).collect::<Vec<_>>().join("; "));
    println!("  bottom 3: {}", recs.iter().rev().take(3).map(|r| format!("{} {}-{} (RS {} RA {})", l.teams[r.0].abbr, r.1, r.2, r.3, r.4)).collect::<Vec<_>>().join("; "));
    let wins: u32 = recs.iter().map(|r| r.1).sum();
    let losses: u32 = recs.iter().map(|r| r.2).sum();
    if wins != losses || wins as usize != reg.len() {
        problems.push(format!("records: {wins} W, {losses} L, {} games", reg.len()));
    }
    for r in &recs {
        if r.1 + r.2 != l.games_each as u32 {
            problems.push(format!("{} played {} games, not {}", l.teams[r.0].abbr, r.1 + r.2, l.games_each));
        }
    }
    let rs: u32 = recs.iter().map(|r| r.3).sum();
    let ra: u32 = recs.iter().map(|r| r.4).sum();
    if rs != ra || rs != bat.runs {
        problems.push(format!("runs: RS {rs} RA {ra} batters' runs {} pitchers' runs {}", bat.runs, pit.runs));
    }
    // Playing time as the year-end growth counts it (league-spec §5.2 item 2).
    let shares = l.shares();
    let mut groups: BTreeMap<&str, Vec<f64>> = BTreeMap::new();
    for (t, club) in l.clubs.iter().enumerate() {
        for id in club {
            let group = if !l.people[id].player.role.is_pitcher() {
                "hitters"
            } else if l.lineups[t].rotation.contains(id) || l.farm.lineups[t].rotation.contains(id)
            {
                "rotation pitchers"
            } else if l.active[t].contains(id) {
                "bullpen pitchers"
            } else {
                "farm bullpen pitchers"
            };
            groups.entry(group).or_default().push(shares[id]);
        }
    }
    for (group, mut share) in groups {
        share.sort_by(f64::total_cmp);
        let n = share.len();
        println!(
            "  growth share of {n} {group}: mean {:.2}, lowest tenth {:.2}, full {:.0}%, under half {:.0}%",
            share.iter().sum::<f64>() / n as f64,
            share[n / 10],
            100.0 * share.iter().filter(|s| **s >= 1.0).count() as f64 / n as f64,
            100.0 * share.iter().filter(|s| **s < 0.5).count() as f64 / n as f64,
        );
    }
    // Pythagorean fit: the spread of wins beyond runs.
    let pyth: Vec<f64> = recs.iter().map(|r| (r.1 as f64 / (r.1 + r.2) as f64) - (r.3 as f64).powf(1.83) / ((r.3 as f64).powf(1.83) + (r.4 as f64).powf(1.83))).collect();
    println!("  win pct minus Pythagorean: max {:+.3} min {:+.3}", pyth.iter().cloned().fold(-9.0, f64::max), pyth.iter().cloned().fold(9.0, f64::min));

    // Games: box scores against records and season totals.
    let mut pitchers_per_side: Vec<usize> = Vec::new();
    let mut starter_outs: Vec<u32> = Vec::new();
    let mut starter_pitches: Vec<u32> = Vec::new();
    let (mut saves, mut holds, mut cg, mut shutouts, mut extra, mut longest) = (0u32, 0u32, 0u32, 0u32, 0u32, 0u8);
    let mut one_run = 0u32;
    let (mut box_bat, mut box_pit) = (BTreeMap::<u32, [u32; 12]>::new(), BTreeMap::<u32, [u32; 9]>::new());
    let mut runs_dist = BTreeMap::<u32, u32>::new();
    let mut reliever_ip: Vec<u32> = Vec::new();
    let mut ids_seen = BTreeSet::new();
    let mut slow: Vec<(u32, u32)> = Vec::new();
    let mut bad_logs = 0;
    for g in &reg {
        if !ids_seen.insert(g.game_id) {
            problems.push(format!("game id {} twice", g.game_id));
        }
        if g.runs[0] == g.runs[1] {
            problems.push(format!("game {} ended level {}-{}", g.game_id, g.runs[0], g.runs[1]));
        }
        slow.push((g.log_bytes, g.game_id));
        let b = match save.box_score(g.game_id) {
            Ok(b) => b,
            Err(e) => {
                bad_logs += 1;
                problems.push(format!("game {} box score: {e:?}", g.game_id));
                continue;
            }
        };
        let fin = b.final_score.unwrap_or((0, 0));
        if (fin.0 as u16, fin.1 as u16) != (g.runs[0], g.runs[1]) {
            problems.push(format!("game {}: record {:?} but box {:?}", g.game_id, g.runs, fin));
        }
        if b.linescore[0].iter().sum::<u32>() != fin.0 || b.linescore[1].iter().sum::<u32>() != fin.1 {
            problems.push(format!("game {}: linescore does not sum to the score", g.game_id));
        }
        if b.innings > 9 {
            extra += 1;
        }
        longest = longest.max(b.innings as u8);
        if (g.runs[0] as i32 - g.runs[1] as i32).abs() == 1 {
            one_run += 1;
        }
        for s in 0..2 {
            *runs_dist.entry(g.runs[s] as u32).or_default() += 1;
            let ps = &b.pitching[s];
            pitchers_per_side.push(ps.len());
            if let Some(st) = ps.iter().find(|p| p.starter) {
                starter_outs.push(st.outs);
                starter_pitches.push(st.pitches);
                if ps.len() == 1 {
                    cg += 1;
                    if g.runs[1 - s] == 0 {
                        shutouts += 1;
                    }
                }
                if st.pitches > bb_game::manager::EMERGENCY_PITCHES {
                    problems.push(format!("game {}: starter {} threw {} pitches", g.game_id, st.name, st.pitches));
                }
            } else {
                problems.push(format!("game {}: side {s} has no starter", g.game_id));
            }
            if ps.iter().filter(|p| p.starter).count() != 1 {
                problems.push(format!("game {}: {} starters on side {s}", g.game_id, ps.iter().filter(|p| p.starter).count()));
            }
            let outs_total: u32 = ps.iter().map(|p| p.outs).sum();
            // The side fielding made 27 outs in 9 innings (more in extras; the home side may
            // make 24 when it wins without batting in the ninth).
            let defending_home = s == 1;
            let expect_min = if defending_home && g.runs[1] < g.runs[0] { 0 } else { 0 };
            let _ = expect_min;
            if outs_total < 24 {
                problems.push(format!("game {}: side {s} pitchers made only {outs_total} outs", g.game_id));
            }
            for p in ps {
                saves += (p.decision == 'S') as u32;
                holds += p.hold as u32;
                if !p.starter {
                    reliever_ip.push(p.outs);
                }
                let e = box_pit.entry(p.player_id).or_default();
                for (i, v) in [p.outs, p.bf, p.h, p.r, p.bb, p.k, p.hr, p.hbp, p.pitches].iter().enumerate() {
                    e[i] += v;
                }
            }
            for x in &b.batting[s] {
                let e = box_bat.entry(x.player_id).or_default();
                for (i, v) in [x.pa, x.ab, x.h, x.doubles, x.triples, x.hr, x.runs, x.rbi, x.bb, x.k, x.hbp, x.sf].iter().enumerate() {
                    e[i] += v;
                }
            }
        }
    }
    let mean_u = |v: &[usize]| v.iter().sum::<usize>() as f64 / v.len() as f64;
    let hist = |v: &[usize]| {
        let mut m = BTreeMap::new();
        v.iter().for_each(|x| *m.entry(*x).or_insert(0u32) += 1);
        m.iter().map(|(k, c)| format!("{k}:{:.1}%", 100.0 * *c as f64 / v.len() as f64)).collect::<Vec<_>>().join(" ")
    };
    println!("\nPITCHER USE");
    println!("  pitchers per team-game {:.2} (MLB 2023-25 about 4.4); distribution {}", mean_u(&pitchers_per_side), hist(&pitchers_per_side));
    let so: f64 = starter_outs.iter().sum::<u32>() as f64 / starter_outs.len() as f64;
    let sp: f64 = starter_pitches.iter().sum::<u32>() as f64 / starter_pitches.len() as f64;
    let mut sorted = starter_outs.clone();
    sorted.sort_unstable();
    println!("  starter innings/start {:.2} (MLB about 5.2), median {:.1}, <3 IP starts {:.1}%, 7+ IP {:.1}%, pitches/start {:.1} (MLB about 88), max pitches {}", so / 3.0, sorted[sorted.len() / 2] as f64 / 3.0, 100.0 * starter_outs.iter().filter(|o| **o < 9).count() as f64 / starter_outs.len() as f64, 100.0 * starter_outs.iter().filter(|o| **o >= 21).count() as f64 / starter_outs.len() as f64, sp, starter_pitches.iter().max().unwrap());
    println!("  relievers: {:.2} IP per appearance; complete games {} ({:.2}% of starts; MLB about 0.6%), shutouts {}", reliever_ip.iter().sum::<u32>() as f64 / reliever_ip.len().max(1) as f64 / 3.0, cg, 100.0 * cg as f64 / starter_outs.len() as f64, shutouts);
    println!("  saves {} ({:.2}% of games; MLB about 0.46 a game over both teams ≈ 1100 a season), holds {}", saves, saves as f64 / n_games, holds);
    println!("  one-run games {:.1}% (MLB about 28%); extra-inning games {:.1}% (MLB about 8–9%); longest game {} innings", 100.0 * one_run as f64 / n_games, 100.0 * extra as f64 / n_games, longest);
    println!("  runs per team-game distribution: {}", (0..=12).map(|r| format!("{r}:{:.1}%", 100.0 * *runs_dist.get(&r).unwrap_or(&0) as f64 / tg)).collect::<Vec<_>>().join(" "));
    slow.sort_unstable();
    let med = slow[slow.len() / 2].0 as f64;
    println!("  log size median {:.0} bytes, largest {} (game {}), {:.1}x the median", med, slow.last().unwrap().0, slow.last().unwrap().1, slow.last().unwrap().0 as f64 / med);

    // Box scores against season totals.
    let mut mism = 0;
    for (id, s) in &l.stats.bat {
        let e = box_bat.get(id).copied().unwrap_or_default();
        let t = [s.pa, s.ab, s.h, s.doubles, s.triples, s.hr, s.runs, s.rbi, s.bb, s.k, s.hbp, s.sf];
        if e != t {
            mism += 1;
            if mism <= 5 {
                problems.push(format!("batter {id}: box sums {e:?} vs season {t:?}"));
            }
        }
    }
    for id in box_bat.keys() {
        if !l.stats.bat.contains_key(id) {
            mism += 1;
            problems.push(format!("batter {id} in box scores but not in season totals"));
        }
    }
    for (id, s) in &l.stats.pit {
        let e = box_pit.get(id).copied().unwrap_or_default();
        let t = [s.outs, s.bf, s.h, s.runs, s.bb, s.k, s.hr, s.hbp, s.pitches];
        if e != t {
            mism += 1;
            if mism <= 10 {
                problems.push(format!("pitcher {id}: box sums {e:?} vs season {t:?}"));
            }
        }
    }
    println!("\nBOX SCORES vs SEASON TOTALS: {} players differ; {} logs unreadable", mism, bad_logs);
    if mism > 5 {
        problems.push(format!("{mism} players' box-score sums differ from the season totals"));
    }

    // Rest: starters by league day.
    let mut starts: BTreeMap<u32, Vec<(u16, u32)>> = BTreeMap::new();
    let mut start_info: BTreeMap<(u32, u32), (u32, usize, u32)> = BTreeMap::new();
    for g in &reg {
        for s in 0..2 {
            starts.entry(g.starters[s]).or_default().push((g.day, g.game_id));
            let club = if s == 0 { g.away } else { g.home } as usize;
            let (pitches, outs) = save.box_score(g.game_id).ok().and_then(|b| b.pitching[s].iter().find(|p| p.starter).map(|p| (p.pitches, p.outs))).unwrap_or((0, 0));
            start_info.insert((g.starters[s], g.game_id), (pitches, club, outs));
        }
    }
    let mut gaps: BTreeMap<u16, u32> = BTreeMap::new();
    let mut short = Vec::new();
    for (id, v) in &mut starts {
        v.sort_unstable();
        for w in v.windows(2) {
            *gaps.entry(w[1].0 - w[0].0).or_default() += 1;
            if w[1].0 - w[0].0 <= 3 {
                short.push((*id, w[0].0, w[1].0));
                let (a, b) = (start_info[&(*id, w[0].1)], start_info[&(*id, w[1].1)]);
                println!("    short rest: {} role {:?}: day {} club {} {} pitches {} outs -> day {} club {} {} pitches {} outs", l.people[id].player.full_name(), l.people[id].player.role, w[0].0, l.teams[a.1].abbr, a.0, a.2, w[1].0, l.teams[b.1].abbr, b.0, b.2);
            }
        }
    }
    println!("\nREST");
    println!("  days between a pitcher's starts: {}", gaps.iter().filter(|(g, _)| **g <= 8).map(|(g, c)| format!("{g}:{c}")).collect::<Vec<_>>().join(" "));
    println!("  starts on 2 days' rest or less (gap <= 3 days): {}  e.g. {}", short.len(), short.iter().take(4).map(|(i, a, b)| format!("{} d{a}->d{b}", l.people[i].player.full_name())).collect::<Vec<_>>().join("; "));
    let one_day_gap = gaps.get(&1).copied().unwrap_or(0) + gaps.get(&0).copied().unwrap_or(0);
    println!("  starter starting on consecutive days (or twice in a day): {one_day_gap}");
    let n_starters = starts.len();
    println!("  distinct starting pitchers {}; starts by the busiest {}", n_starters, starts.values().map(|v| v.len()).max().unwrap_or(0));
    let non_sp: Vec<_> = starts.iter().filter(|(id, _)| l.people.get(id).map_or(false, |p| p.player.role != Role::SP)).collect();
    println!("  starts by pitchers whose role is not SP: {} pitchers, {} starts", non_sp.len(), non_sp.iter().map(|(_, v)| v.len()).sum::<usize>());

    // Relievers: consecutive days from the arm records (the load the manager sees), by day.
    let mut run_hist: BTreeMap<u32, u32> = BTreeMap::new();
    let (mut four_plus, mut max_run, mut two_games_one_day) = (0, (0u32, 0u32), 0);
    let mut apps_per_season: Vec<u32> = Vec::new();
    let mut heavy: Vec<(u32, u16, u16)> = Vec::new();
    for (id, outs) in &l.arms {
        let days: BTreeSet<u16> = outs.iter().map(|o| o.day).collect();
        let mut by_day: BTreeMap<u16, u32> = BTreeMap::new();
        for o in outs {
            *by_day.entry(o.day).or_default() += 1;
            if u32::from(o.pitches) > bb_game::manager::EMERGENCY_PITCHES {
                println!("    heavy outing: {} day {} {} pitches {}", l.people[id].player.full_name(), o.day, o.pitches, if bb_league::schedule::is_farm(o.game_id) { "(farm game)" } else if bb_league::schedule::is_playoff(o.game_id) { "(playoff)" } else { "(league)" });
                heavy.push((*id, o.day, o.pitches));
                problems.push(format!("{} threw {} pitches in one game (day {}, game {})", l.people[id].player.full_name(), o.pitches, o.day, o.game_id));
            }
        }
        two_games_one_day += by_day.values().filter(|c| **c > 1).count();
        let mut run = 0u32;
        let mut prev: Option<u16> = None;
        let is_rp = l.people.get(id).map_or(false, |p| p.player.role == Role::RP);
        for d in &days {
            run = if prev.map_or(false, |p| p + 1 == *d) { run + 1 } else { 1 };
            prev = Some(*d);
            if is_rp {
                *run_hist.entry(run).or_default() += 1;
                if run > max_run.0 {
                    max_run = (run, *id);
                }
            }
        }
        if is_rp {
            apps_per_season.push(days.len() as u32);
            if days.iter().zip(days.iter().skip(1)).zip(days.iter().skip(2)).zip(days.iter().skip(3)).any(|(((a, b), c), d)| *b == a + 1 && *c == a + 2 && *d == a + 3) {
                four_plus += 1;
            }
        }
    }
    println!("  relievers (RP) appearances ending a run of N days in a row: {}", run_hist.iter().map(|(k, c)| format!("{k}:{c}")).collect::<Vec<_>>().join(" "));
    println!("  RPs who pitched 4+ days in a row at least once: {four_plus}; longest run {} days ({}); outings over 120 pitches {}; a pitcher in two games one day: {two_games_one_day}", max_run.0, l.people.get(&max_run.1).map_or("?".into(), |p| p.player.full_name()), heavy.len());
    if let (Some(mx), n) = (apps_per_season.iter().max(), apps_per_season.len()) {
        println!("  RP appearances in the season: mean {:.1}, max {mx} (MLB top relievers 70-80), {n} RPs used", apps_per_season.iter().sum::<u32>() as f64 / n as f64);
    }

    // Rosters.
    println!("\nROSTERS");
    let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
    let mut sizes = Vec::new();
    let mut act_sizes = Vec::new();
    let mut pit_counts = Vec::new();
    for (c, ids) in l.clubs.iter().enumerate() {
        sizes.push(ids.len());
        for id in ids {
            if let Some(prev) = seen.insert(*id, c) {
                problems.push(format!("player {id} on clubs {prev} and {c}"));
            }
        }
        let act = &l.active[c];
        act_sizes.push(act.len());
        if act.len() != 26 {
            problems.push(format!("{} has {} on the active roster", l.teams[c].abbr, act.len()));
        }
        for id in act {
            if !ids.contains(id) {
                problems.push(format!("{}: active player {id} not on the club", l.teams[c].abbr));
            }
        }
        let pc = act.iter().filter(|id| l.people[id].player.role.is_pitcher()).count();
        pit_counts.push(pc);
        if !(11..=15).contains(&pc) {
            problems.push(format!("{} carries {pc} pitchers", l.teams[c].abbr));
        }
        let dup: BTreeSet<_> = act.iter().collect();
        if dup.len() != act.len() {
            problems.push(format!("{} active roster has a duplicate", l.teams[c].abbr));
        }
    }
    for id in &l.free_agents {
        if let Some(c) = seen.get(id) {
            problems.push(format!("free agent {id} also on club {c}"));
        }
    }
    for id in seen.keys().chain(l.free_agents.iter()) {
        if !l.people.contains_key(id) {
            problems.push(format!("player {id} on a roster has no record"));
        }
    }
    println!("  club sizes {}..{}; active sizes {}..{}; pitchers on the active 26: {}..{}; free agents {}", sizes.iter().min().unwrap(), sizes.iter().max().unwrap(), act_sizes.iter().min().unwrap(), act_sizes.iter().max().unwrap(), pit_counts.iter().min().unwrap(), pit_counts.iter().max().unwrap(), l.free_agents.len());
    let ages: Vec<i32> = l.clubs.iter().flatten().map(|id| l.people[id].player.age(l.season)).collect();
    println!("  mean age on clubs {:.1}, min {}, max {}", ages.iter().sum::<i32>() as f64 / ages.len() as f64, ages.iter().min().unwrap(), ages.iter().max().unwrap());
    // Anyone with big-league stats and not on a club.
    let off: Vec<_> = l.stats.bat.keys().chain(l.stats.pit.keys()).filter(|id| !seen.contains_key(id) && !l.free_agents.contains(id)).collect();
    println!("  players with stats this season now off every club and not free agents: {} (retired or cut is normal after an offseason)", off.len());

    // Leaders sanity.
    let team_games = l.games_each as f64;
    let q: Vec<_> = l.stats.bat.iter().filter(|(_, b)| b.pa as f64 >= 3.1 * team_games).collect();
    let best_avg = q.iter().map(|(_, b)| b.avg()).fold(0.0, f64::max);
    let worst_avg = q.iter().map(|(_, b)| b.avg()).fold(1.0, f64::min);
    let hr_max = l.stats.bat.values().map(|b| b.hr).max().unwrap_or(0);
    let k_max = l.stats.pit.values().map(|p| p.k).max().unwrap_or(0);
    let w_max = l.stats.pit.values().map(|p| p.w).max().unwrap_or(0);
    let mut sp_outs: Vec<u32> = l.stats.pit.values().map(|p| p.outs).collect();
    sp_outs.sort_unstable_by(|a, b| b.cmp(a));
    println!("\nLEADERS: qualified {} hitters, best AVG {:.3}, worst {:.3}; HR leader {}; K leader {}; W leader {}; most IP {:.1}", q.len(), best_avg, worst_avg, hr_max, k_max, w_max, sp_outs[0] as f64 / 3.0);
    let champ = l.playoffs.as_ref().and_then(|p| p.champion);
    println!("  champion {:?}; playoff games {}", champ.map(|c| l.teams[c as usize].name()), l.games.iter().filter(|g| g.playoff).count());

    if !l.history.is_empty() {
        println!("\nFINISHED SEASONS (players on a club; speeds in m/s)");
        println!(
            "  season  games  runs    K%   BB%    HR   age  fastball    bat  sprint  hitters  pitchers  best  worst  champion"
        );
        for h in &l.history {
            let v = &h.level;
            let pct = |r: &bb_league::season::ClubRecord| r.w as f64 / (r.w + r.l).max(1) as f64;
            let best = h.records.iter().map(pct).fold(0.0, f64::max);
            let worst = h.records.iter().map(pct).fold(1.0, f64::min);
            println!(
                "  {:>6} {:>6} {:>5.2} {:>5.1} {:>5.1} {:>5.2} {:>5.2} {:>9.2} {:>6.2} {:>7.3} {:>8.2} {:>9.2} {:>5.3}  {:>5.3}  {}",
                h.season,
                h.games,
                h.runs_per_team_game,
                h.k_pct,
                h.bb_pct,
                h.hr_per_team_game,
                v.mean_age,
                v.fastball_mps,
                v.bat_speed_mps,
                v.sprint_mps,
                v.hitter_value,
                v.pitcher_value,
                best,
                worst,
                h.champion
                    .map_or("none".to_string(), |c| l.teams[c as usize].name())
            );
        }
    }

    println!("\nPROBLEMS FOUND: {}", problems.len());
    for p in problems.iter().take(60) {
        println!("  - {p}");
    }
    if problems.len() > 60 {
        println!("  ... and {} more", problems.len() - 60);
    }
}
