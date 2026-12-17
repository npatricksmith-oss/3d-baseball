//! Diagnostic (pitchers' ground-ball misses, 2026-12-05): every first glove attempt of the
//! pitcher (and catcher) on a batted ball, one line each. `-- [first seed] [games]`.
use bb_game::live::read_trace;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let first: u64 = a.first().and_then(|s| s.parse().ok()).unwrap_or(0);
    let games: u64 = a.get(1).and_then(|s| s.parse().ok()).unwrap_or(300);
    let fattrs: [bb_game::play::FielderAttrs; 9] = core::array::from_fn(bb_game::play::FielderAttrs::average);
    read_trace::ON.with(|x| x.set(true));
    for seed in first..first + games {
        let mut g = bb_game::game::Game::new(seed, true).with_fielders(fattrs);
        loop {
            read_trace::take();
            read_trace::take_caps();
            let Some(step) = g.step_pitch() else { break };
            read_trace::take();
            let caps = read_trace::take_caps();
            if step.batted.is_none() {
                continue;
            }
            // A ball in play: launch, who touched it first (pocket or rim), the batter's result.
            let pa_batter = step.rules_events.iter().find_map(|e| match e {
                bb_rules::Event::PlateAppearanceEnded { batter, result: bb_rules::PaResult::BattedBall } => Some(*batter),
                _ => None,
            });
            if let (Some(b), Some((ev, la, spray))) = (pa_batter, step.record.batted) {
                let outcome = step.scorer_ruling.unwrap().outcome;
                let reached = bb_game::game::reached_first(b, &step.rules_events, &step.facts);
                let hit = matches!(outcome, bb_stats::scorer::Outcome::Hit(_));
                let first_att = caps.iter().find(|c| c.i < 9 && !c.thrown).map(|c| c.i as i32).unwrap_or(-1);
                let first_touch = caps.iter().find(|c| c.i < 9 && !c.thrown && c.d <= 0.12).map(|c| c.i as i32).unwrap_or(-1);
                let p_att = caps.iter().find(|c| c.i == 0 && !c.thrown);
                let t0 = step.batted.as_ref().map(|p| p.t_start()).unwrap_or(0.0);
                let (pd, pv, pt) = p_att.map(|c| (c.d, c.v, c.t - t0)).unwrap_or((-1.0, 0.0, 0.0));
                // BIP ev la spray reached hit first_att first_touch p_d p_v p_t
                // The batter's side from where he stands at release (recorded games only): R stands on the third-base side.
                let side = step.viz.standing.iter().find(|(id, _)| id & 0x80 == 0 && *id == b).map(|(_, p)| if p.x < 0.0 { "R" } else { "L" }).unwrap_or("?");
                println!("BIP {ev:.2} {:.2} {:.2} {} {} {first_att} {first_touch} {pd:.4} {pv:.2} {pt:.3} {side}", la.to_degrees(), spray.to_degrees(), reached as u8, hit as u8);
            }
            let mut seen = [false; 9];
            for (k, c) in caps.iter().enumerate() {
                if c.i >= 9 || seen[c.i] {
                    continue;
                }
                seen[c.i] = true;
                if c.i <= 1 && !c.thrown {
                    // CAP who k(order) air ext dive t view v horiz z sigma d
                    let bp = step.batted.as_ref().map(|p| p.at(c.t).0).unwrap_or(bb_math::Vec3::ZERO);
                    println!("CAP {} {} {} {} {} {:.3} {:.4} {:.2} {:.3} {:.3} {:.4} {:.4} {:.2} {:.2}", c.i, k, c.in_air as u8, c.extending as u8, c.diving as u8, c.t, c.view, c.v, c.horiz, c.z, c.sigma, c.d, bp.x, bp.y);
                }
            }
        }
    }
}
