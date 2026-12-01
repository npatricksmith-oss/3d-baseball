//! Plate-discipline probe: on swings, by pitch type, the aim error at contact depth (timing,
//! vertical, horizontal), the commit error, the batter's read of the type, and the whiff share.
//! Usage: `cargo run --release -p bb_game --example discipline_probe -- [games] [seed0]`
use bb_game::game::Game;
use bb_observe::PitchType;

#[derive(Default)]
struct Acc { n: f64, sw: f64, con: f64, read_ok: f64, rw: f64, t: [f64; 2], z: [f64; 2], x: [f64; 2], ct: [f64; 2], cz: [f64; 2], et: [f64; 2], ez: [f64; 2], ne: f64, kt: [f64;2], nk: f64 }
fn add(a: &mut [f64; 2], v: f64) { a[0] += v; a[1] += v * v; }
fn ms(a: &[f64; 2], n: f64) -> (f64, f64) { let m = a[0] / n.max(1.0); (m, (a[1] / n.max(1.0) - m * m).max(0.0).sqrt()) }

fn main() {
    let games: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let seed0: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(0);
    let types = [PitchType::FourSeam, PitchType::Slider, PitchType::Changeup, PitchType::Curveball];
    let mut acc: Vec<Acc> = (0..4).map(|_| Acc::default()).collect();
    for seed in seed0..seed0 + games {
        let mut g = Game::with_population(seed, true, &bb_game::population::Population::default());
        while let Some(st) = g.step_pitch() {
            let r = &st.record;
            let Some(i) = types.iter().position(|t| *t == r.ty) else { continue };
            let a = &mut acc[i];
            a.n += 1.0;
            if !r.swung || r.check_swing { continue; }
            a.sw += 1.0;
            a.con += r.contact as u32 as f64;
            a.read_ok += (r.read == r.ty) as u32 as f64;
            a.rw += r.read_weight;
            if let Some(e) = r.aim_error { add(&mut a.t, e.z * 1e3); add(&mut a.z, e.y * 100.0); add(&mut a.x, e.x * 100.0); }
            if let Some(e) = r.commit_error { add(&mut a.ct, e.z * 1e3); add(&mut a.cz, e.y * 100.0); }
            if let Some(e) = r.est_error { a.ne += 1.0; add(&mut a.et, e.z * 1e3); add(&mut a.ez, e.y * 100.0); }
            if let Some(e) = r.known_gap { a.nk += 1.0; add(&mut a.kt, e.z * 1e3); }
        }
    }
    println!("type        swings con%  read-ok%  rw    | final t ms (mean±sd)  z cm         x cm        | commit t ms   z cm        | est t ms     z cm        | known gap t ms");
    for (i, a) in acc.iter().enumerate() {
        let s = a.sw;
        let (tm, ts) = ms(&a.t, s); let (zm, zs) = ms(&a.z, s); let (xm, xs) = ms(&a.x, s);
        let (ctm, cts) = ms(&a.ct, s); let (czm, czs) = ms(&a.cz, s);
        let (etm, ets) = ms(&a.et, a.ne); let (ezm, ezs) = ms(&a.ez, a.ne);
        let (ktm, kts) = ms(&a.kt, a.nk);
        println!("{:10?} {:7} {:5.1} {:7.1} {:5.2} | {:6.1}±{:5.1} {:6.2}±{:5.2} {:6.2}±{:5.2} | {:6.1}±{:5.1} {:6.2}±{:5.2} | {:6.1}±{:5.1} {:6.2}±{:5.2} | {:6.1}±{:5.1}",
            types[i], s as u64, 100.0 * a.con / s.max(1.0), 100.0 * a.read_ok / s.max(1.0), a.rw / s.max(1.0), tm, ts, zm, zs, xm, xs, ctm, cts, czm, czs, etm, ets, ezm, ezs, ktm, kts);
    }
}
