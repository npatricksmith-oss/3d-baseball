//! The swing's turn near contact: attack direction (AD, pull-positive) against intercept depth
//! when the same planned swing meets the pitch early or late (contact-time shifts of −24..+24 ms).
//! Statcast (R13 F6): +1.48° of AD per inch further out front. Cage, average RHB, middle
//! four-seamer. Optional template overrides as `key=value`: q (hand_rate_ratio), lag (λ_c, °),
//! bpeak (bat bump peak, ms), bw (bat bump width, ms), hw (hands' bump width, ms), cx (center_x, m).
//! `cargo run --release -p bb_game --example turn_probe -- [key=value ...]`
use bb_agents::pitcher::PitchIntent;
use bb_agents::swing::{Placement, apply_placement};
use bb_game::cage::Cage;
use bb_math::Vec3;
use bb_math::units::DEG;
use bb_observe::PitchType;
use bb_physics::contact::{BatPose, Detection, detect};
use bb_world::pitch::pitch_flight;

const IN: f64 = 0.0254;
fn az(v: Vec3) -> f64 { (-v.x).atan2(v.y) / DEG }

fn main() {
    let mut c = Cage::average();
    for a in std::env::args().skip(1) {
        let (k, v) = a.split_once('=').expect("key=value");
        let v: f64 = v.parse().unwrap();
        match k {
            "q" => c.template.hand_rate_ratio = v,
            "lag" => c.template.lag_c = v * DEG,
            "bpeak" => c.template.bat_peak = v * 1e-3,
            "bw" => c.template.bat_width = v * 1e-3,
            "hw" => c.template.hand_width = v * 1e-3,
            "cx" => c.template.center_x = v,
            _ => panic!("unknown key {k}"),
        }
    }
    let uss = c.bat.profile.length() - c.bat.contact.ss_from_tip;
    let u_cm = c.bat.mass.u_cm;
    let mut rows = Vec::new();
    for (tx, tz) in [(-0.15, 0.75), (0.0, 0.75), (0.15, 0.75), (0.0, 0.55), (0.0, 0.95)] {
        let rel = c.release(&PitchIntent { ty: PitchType::FourSeam, target_x: tx, target_z: tz });
        let tr = pitch_flight(&c.env, rel);
        let Some(plan) = c.plan_perfect(rel, None) else { continue };
        let (mut xs, mut ys) = (Vec::new(), Vec::new());
        let mut line = String::new();
        for ms in [-24.0, -16.0, -8.0, 0.0, 8.0, 16.0, 24.0] {
            let sw = apply_placement(&plan, &Placement { t_shift: ms * 1e-3, ..Default::default() });
            if let Detection::Contact(cp) = detect(&tr, &sw, &c.bat.profile, &c.env.ball) {
                let k = sw.at(cp.t);
                let v = k.point_velocity(k.point(uss), u_cm);
                let ball_y = tr.at(cp.t).0.y;
                xs.push(ball_y / IN);
                ys.push(az(v));
                line += &format!(" {ms:+3.0}ms: y {:5.1}in AD {:+5.1} v {:4.1} |", ball_y / IN, az(v), v.norm() / 0.44704);
            } else {
                line += &format!(" {ms:+3.0}ms: miss |");
            }
        }
        let n = xs.len() as f64;
        let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
        let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
        let sxx: f64 = xs.iter().map(|x| (x - mx) * (x - mx)).sum();
        let slope = sxy / sxx;
        rows.push(slope);
        println!("pitch x {tx:+.2} z {tz:.2}: AD per inch out front {slope:+.2}\n  {line}");
    }
    println!("mean slope {:+.2} °/in (Statcast +1.48)", rows.iter().sum::<f64>() / rows.len() as f64);
}
