//! Diagnostic: one play's outfielders' tracks every 0.1 s from the pitch's release (position,
//! speed, ft and ft/s). `-- <seed> <play>`.
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = a[0].parse().unwrap();
    let play: u32 = a[1].parse().unwrap();
    let mut g = bb_game::game::Game::new(seed, true);
    while let Some(step) = g.step_pitch() {
        if (step.play as u32) != play {
            continue;
        }
        let t_rel = step.pitch_flight.first().t;
        if let Some(path) = &step.batted {
            println!("first bounce {:?} walls {:?}", path.first_bounce(), path.walls.first());
        }
        for (id, tr) in &step.viz.actors {
            if !(7..=9).contains(&(id & 0x7F)) { continue; }
            print!("pos {}:", id & 0x7F);
            let mut prev: Option<(f64, bb_math::Vec3)> = None;
            let mut k = 0;
            for &(t, p) in tr {
                if t < t_rel + 0.1 * k as f64 - 1e-9 { continue; }
                let v = prev.map_or(0.0, |(t0, p0)| (p.x - p0.x).hypot(p.y - p0.y) / (t - t0).max(1e-9) / 0.3048);
                print!(" [{:.1} ({:.1},{:.1}) {:.1}]", t - t_rel, p.x / 0.3048, p.y / 0.3048, v);
                prev = Some((t, p));
                k += 1;
                if k > 40 { break; }
            }
            println!();
        }
        for f in &step.facts { if format!("{f:?}").contains("FirstStep") { println!("{f:?}"); } }
        break;
    }
}
