//! Diagnostic (balls at the wall, 2026-12-08): one play's ball and the first securing fielder
//! every 0.2 s from contact. `-- <seed> <play>`.
use bb_game::{game::Game, play::FielderAttrs};
use bb_rules::Input;
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let seed: u64 = a[0].parse().unwrap();
    let play: u32 = a[1].parse().unwrap();
    let mut g = Game::new(seed, true).with_fielders(core::array::from_fn(FielderAttrs::average));
    while let Some(st) = g.step_pitch() {
        if st.play as u32 != play { continue; }
        let Some(path) = &st.batted else { return };
        let f = &st.facts;
        let t_c = f.iter().find_map(|x| match *x { Input::BatContact { t } => Some(t), _ => None }).unwrap();
        let (ts, who) = f.iter().find_map(|x| match *x { Input::GloveSecured { t, fielder, .. } => Some((t, fielder)), _ => None }).unwrap();
        println!("walls {:?}", path.walls.iter().map(|w| (w.0 - t_c, w.1, w.2)).collect::<Vec<_>>());
        let tr = &st.viz.actors.iter().find(|(id, _)| *id == who).unwrap().1;
        let at = |t: f64| tr.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())).map(|p| p.1).unwrap();
        let mut t = t_c + 1.0;
        while t <= ts + 0.2 {
            let (p, v) = path.at(t);
            let q = at(t); let q2 = at(t + 0.05);
            println!("{:5.2} ball ({:6.1},{:6.1},{:4.2}) v ({:5.1},{:5.1},{:4.1}) | F{who} ({:6.1},{:6.1}) sp {:4.1} dist {:5.1}", t - t_c, p.x, p.y, p.z, v.x, v.y, v.z, q.x, q.y, (q2 - q).norm() / 0.05, (p - q).norm());
            t += 0.2;
        }
        println!("secure {:.2}", ts - t_c);
        return;
    }
}
