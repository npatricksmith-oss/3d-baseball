//! How far a league's hitters are apart, plate appearance by plate appearance (issue #909).
//!
//! `cargo run --release -p bb_league --example hitter_spread -- <league seed> <plate appearances a hitter> <out.csv> [Attribute=share ...]`
//!
//! Takes the nine regular hitters of each of 30 clubs and lets each one bat against pitchers of
//! the league, without fielders. One row a hitter: his grades and his counts, and in
//! `<out.csv>.bip` one row for each ball in play (exit speed, launch angle, spray, distance).
//! `analysis/league/hitter_spread.py` compares them with the hitters of MLB.
//!
//! `Attribute=share` tries a smaller step: every hitter keeps this share of his distance from
//! grade 50 in it (`Vision=0.5`).

use bb_game::pa::{Knobs, Matchup, PA_PLAY_STRIDE, PaResult, simulate_pa};
use bb_league::attr::{Attr, value_of};
use bb_league::game_spec;
use bb_league::role::Role;
use bb_league::season::League;
use bb_observe::{Bats, Hand};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering};

const PA_A_PITCHER: u32 = 5;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = args[0].parse().expect("a league seed");
    let n: u32 = args[1].parse().expect("plate appearances");
    let shares: Vec<(Attr, f64)> = args[3..]
        .iter()
        .map(|s| {
            let (name, share) = s.split_once('=').expect("Attribute=share");
            let attr = Attr::ALL.into_iter().find(|a| a.name() == name);
            (attr.expect("an attribute"), share.parse().expect("a share"))
        })
        .collect();
    let league = League::new(seed, 30, 162).expect("a league");
    let mut hitters = Vec::new();
    for lineup in &league.lineups {
        hitters.extend(lineup.order.iter().map(|id| {
            let mut p = league.people[id].clone();
            for &(a, share) in &shares {
                let g = p.attrs.grade(a, p.player.role);
                p.attrs
                    .set(a, value_of(a, p.player.role, 50.0 + share * (g - 50.0)));
            }
            p
        }));
    }
    // Three batters in five face a starter.
    let pitchers: Vec<_> = league
        .active
        .iter()
        .zip(&league.lineups)
        .flat_map(|(active, lineup)| {
            let pen = active.iter().filter(|id| {
                league.people[id].player.role == Role::RP && !lineup.rotation.contains(id)
            });
            lineup.rotation.iter().chain(pen)
        })
        .map(|id| &league.people[id])
        .collect();
    let next = AtomicUsize::new(0);
    let rows = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..bb_league::runner::all_threads() {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    let Some(h) = hitters.get(i) else { break };
                    let role = h.player.role;
                    // results, then pitches, zone, swings in and out of the zone, contacts in and out
                    let mut c = [0u32; 11];
                    let mut bip = Vec::new();
                    for k in 0..n.div_ceil(PA_A_PITCHER) {
                        let p = pitchers[(i * 37 + k as usize * 101) % pitchers.len()];
                        let mut b = game_spec::batter(h);
                        b.bats = match (h.player.bats, p.player.throws) {
                            (Bats::Left, _) | (Bats::Switch, Hand::Right) => Hand::Left,
                            _ => Hand::Right,
                        };
                        let mu = Matchup::of(
                            game_spec::pitcher(p),
                            game_spec::arsenal(p),
                            b,
                            game_spec::perception(&h.attrs, role),
                            game_spec::discipline(&h.attrs, role),
                            Knobs::calibrated_m3(),
                        );
                        for j in 0..PA_A_PITCHER {
                            let first = (k * PA_A_PITCHER + j) * PA_PLAY_STRIDE;
                            let pa = simulate_pa(&mu, seed * 1_000_003 + i as u64, first);
                            c[match pa.result {
                                PaResult::Strikeout => 0,
                                PaResult::Walk => 1,
                                PaResult::HitByPitch => 2,
                                PaResult::InPlay => 3,
                                PaResult::Unresolved => 4,
                            }] += 1;
                            for x in &pa.pitches {
                                let out = !x.in_zone as usize;
                                c[5] += 1;
                                c[6] += x.in_zone as u32;
                                c[7 + out] += x.swung as u32;
                                c[9 + out] += (x.swung && x.contact) as u32;
                            }
                            if pa.result == PaResult::InPlay {
                                let last = pa.pitches.last().expect("a pitch");
                                let (ev, la, spray) = last.batted.expect("a batted ball");
                                bip.push((ev, la, spray, last.projected_distance_m.unwrap_or(0.0)));
                            }
                        }
                    }
                    rows.lock().unwrap().push((i, c, bip));
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by_key(|r| r.0);
    let mut out = std::fs::File::create(&args[2]).expect("the output file");
    let mut balls = std::io::BufWriter::new(
        std::fs::File::create(format!("{}.bip", args[2])).expect("the output file"),
    );
    let grades: Vec<_> = Attr::ALL
        .iter()
        .map(|a| format!("g_{}", a.name()))
        .collect();
    writeln!(
        out,
        "i,role,age,k,bb,hbp,bip,none,pitches,zone,z_swing,o_swing,z_contact,o_contact,bat_mps,{}",
        grades.join(",")
    )
    .unwrap();
    writeln!(balls, "i,ev_mps,la,spray,dist_m").unwrap();
    for (i, c, bip) in rows {
        let h = &hitters[i];
        let role = h.player.role;
        let g: Vec<_> = Attr::ALL
            .iter()
            .map(|a| format!("{:.2}", h.attrs.grade(*a, role)))
            .collect();
        let c: Vec<_> = c.iter().map(u32::to_string).collect();
        writeln!(
            out,
            "{i},{},{},{},{:.3},{}",
            role.code(),
            h.player.age(league.season),
            c.join(","),
            h.attrs.get(Attr::BatSpeed),
            g.join(",")
        )
        .unwrap();
        for (ev, la, spray, dist) in bip {
            writeln!(
                balls,
                "{i},{ev:.2},{:.2},{:.2},{dist:.1}",
                la.to_degrees(),
                spray.to_degrees()
            )
            .unwrap();
        }
    }
}
