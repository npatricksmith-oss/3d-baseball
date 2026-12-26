//! The steal race's real chance of safe against the runner's believed margin, by speed and
//! lead (agent-models §6.1, "The steal"): average catcher and cover man, the pitch caught at
//! 0.43 s. cargo run --release -p bb_game --example steal_chance [n]
use bb_game::play::{FielderAttrs, home_positions_for};
use bb_game::steal::{StealInput, race, second_base_cover};

fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|a| a.parse().ok()).unwrap_or(4000);
    let env = bb_physics::FlightEnv::default_env();
    let sh = bb_agents::running::ShuffleParams::default();
    let sp = bb_agents::running::StealParams::default();
    for ft in [26.0, 27.0, 28.0, 28.5, 29.0, 29.5, 30.0] {
        for lead in [bb_agents::running::LeadSize::Normal, bb_agents::running::LeadSize::Big] {
            let v = ft * 0.3048;
            let (mut safe, mut m) = (0u32, 0.0);
            for play in 0..n {
                let bats = if play % 2 == 0 { bb_observe::Hand::Right } else { bb_observe::Hand::Left };
                let home = home_positions_for(bats, true, false, 0);
                let c = second_base_cover(bats);
                let r = race(&StealInput {
                    env: &env,
                    seed: 5,
                    play,
                    catcher: 0x0182,
                    catcher_attrs: FielderAttrs::average(1),
                    catcher_pos: home[1],
                    cover: 0x0181 + c as u16,
                    cover_attrs: FielderAttrs::average(c),
                    cover_pos: home[c],
                    runner: 3,
                    from: 1,
                    primary_s: bb_game::live::primary_s(1, lead),
                    v_max: v,
                    tau: bb_agents::running::LEAGUE_TAU_S,
                    shuffle: sh,
                    t_catch: 0.43,
                    t_cover_go: (bb_agents::running::ShuffleParams::default().steal_go_s + 0.55)
                        .min(0.43)
                        + bb_game::play::IF_REACTION_S,
                    others: &[],
                });
                safe += r.safe as u32;
                if r.t_tag.is_finite() { m += r.t_tag - r.t_touch; }
            }
            let believed = sp.margin_s(sh.steal_go_s, bb_agents::running::primary_lead_m(1, lead), v, bb_agents::running::LEAGUE_TAU_S, 0.0);
            println!("{ft:.1} ft/s {lead:?}: safe {:.1}%  real margin {:+.3} s  believed {:+.3} s  believed P {:.2}", 100.0 * safe as f64 / n as f64, m / n as f64, believed, bb_agents::running::phi(believed / 0.2));
        }
    }
}
