//! Where the catcher's steal throw reaches second base, relative to the bag: along the
//! runner's line (toward first, +), across it (toward the mound side, +), and its height.
//! cargo run --release -p bb_game --example steal_throw_spread [n]
use bb_game::play::{FielderAttrs, base_pos, home_positions_for};
use bb_game::steal::{StealInput, race, second_base_cover};
use bb_physics::flight::FlightEnv;
fn main() {
    let n: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(2000);
    let env = FlightEnv::default_env();
    let bag = base_pos(2);
    let along = (base_pos(1) - bag).normalized();
    let across = bb_math::Vec3::new(-along.y, along.x, 0.0);
    println!("bats,along,across,z,off,tag_minus_receive,margin,safe,dist,pop");
    for bats in [bb_observe::Hand::Right, bb_observe::Hand::Left] {
        let home = home_positions_for(bats, true, false, 0);
        let c = second_base_cover(bats);
        let mut g = bb_math::KeyedRng::new(bb_math::RngKey { game_seed: 99, play_index: bats as u32, agent_id: 0, purpose: bb_math::Purpose::AgentPolicy, sub_index: 0 });
        for play in 0..n {
            // Runners as Statcast's stealers: sprint speed 28.2 ± 1.07 ft/s, and leads that spread the distance at the catch.
            let v = (28.2 + 1.07 * g.truncated_normal(3.0)) * 0.3048;
            let lead = 1.0 * g.truncated_normal(3.0);
            let inp = StealInput {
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
                primary_s: bb_game::live::primary_s(1, bb_agents::running::LeadSize::Normal) + lead,
                v_max: v,
                tau: bb_agents::running::LEAGUE_TAU_S,
                shuffle: bb_agents::running::ShuffleParams::default(),
                t_catch: 0.43,
                t_cover_go: (bb_agents::running::ShuffleParams::default().steal_go_s + 0.55)
                    .min(0.43)
                    + bb_game::play::IF_REACTION_S,
                others: &[],
            };
            let r = race(&inp);
            let d = r.receive_at - bb_math::Vec3::new(bag.x, bag.y, 0.0);
            println!("{:?},{:.3},{:.3},{:.3},{:.3},{:.3},{:.3},{},{:.3},{:.4}", bats, d.dot(along), d.dot(across), r.receive_at.z, r.off_m, r.t_tag - r.t_receive, r.t_tag - r.t_touch, r.safe as u8, r.dist_at_catch_ft, r.pop_s);
        }
    }
}
