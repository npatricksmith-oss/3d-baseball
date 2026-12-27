//! The steal race against Statcast's: caught-stealing rate by the runner's distance from
//! second when the catcher catches the pitch and the pop time, for a base stealer of
//! Statcast's speed (28.5 ft/s), with his primary lead spread so the distances cover
//! Statcast's (analysis/statcast/catcher_throwing.py prints the MLB table).
//!
//! cargo run --release -p bb_game --example steal_race_table [n]
use bb_game::play::{FielderAttrs, home_positions_for};
use bb_game::steal::{StealInput, race, second_base_cover};
use std::collections::BTreeMap;

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(40000);
    let env = bb_physics::FlightEnv::default_env();
    let sh = bb_agents::running::ShuffleParams::default();
    let mut cells: BTreeMap<(i32, i32), (u32, u32)> = BTreeMap::new();
    let (mut margin_sum, mut k) = (0.0, 0u32);
    for play in 0..n {
        let bats = if play % 2 == 0 { bb_observe::Hand::Right } else { bb_observe::Hand::Left };
        let home = home_positions_for(bats, true, false, 0);
        let c = second_base_cover(bats);
        // Leads 1-5 m (Statcast's distances at the plate run 48-63 ft).
        let lead = 1.0 + 4.0 * ((play as f64 * 0.618_034) % 1.0);
        let r = race(&StealInput {
            env: &env,
            seed: 11,
            play,
            catcher: 0x0182,
            catcher_attrs: FielderAttrs::average(1),
            catcher_pos: home[1],
            cover: 0x0181 + c as u16,
            cover_attrs: FielderAttrs::average(c),
            cover_pos: home[c],
            runner: 3,
            from: 1,
            primary_s: 27.432 + lead,
            v_max: 28.5 * 0.3048,
            tau: bb_agents::running::LEAGUE_TAU_S,
            shuffle: sh,
            t_catch: 0.43,
            t_cover_go: (bb_agents::running::ShuffleParams::default().steal_go_s + 0.55).min(0.43)
                + bb_game::play::IF_REACTION_S,
            others: &[],
        });
        let db = (r.dist_at_catch_ft / 3.0).floor() as i32 * 3;
        let pb = (r.pop_s * 10.0).round() as i32;
        let e = cells.entry((db, pb)).or_default();
        e.0 += 1;
        e.1 += (!r.safe) as u32;
        if r.t_tag.is_finite() { margin_sum += r.t_tag - r.t_receive; k += 1; }
    }
    println!("mean catch-to-tag {:.3} s", margin_sum / k as f64);
    println!("dist   pop 1.8          pop 1.9          pop 2.0          pop 2.1");
    for db in (45..72).step_by(3) {
        let mut line = format!("{db:2}-{:2} ", db + 3);
        for pb in 18..=21 {
            match cells.get(&(db, pb)) {
                Some(&(a, cs)) if a >= 20 => line += &format!("  {:5.1}% ({a:5})", 100.0 * cs as f64 / a as f64),
                _ => line += "        -        ",
            }
        }
        println!("{line}");
    }
}
