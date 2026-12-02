//! The sim's contact against Kidokoro & Yanai's measured regression for the ball's horizontal
//! direction (Japan J. Phys. Educ. Hlth. Sport Sci., early view; 16 college hitters, machine
//! fastballs 31.4 m/s, 1000 fps, Table 2): direction = 1.660·θH − 0.055·θV·θimp + 7.583
//! (R² 0.843, SEE 16.45°). θH: the bat's long axis projected on the ground, from +X, pull
//! positive. θV: the head's drop below the knob. θimp: the line of impact above the horizontal,
//! in the plane square to the bat, positive when the bat meets the lower half of the ball.
//! Direction: the ball's velocity just after impact, pull positive. Cage, average RHB, middle
//! four-seamer; timing shifts −12..+12 ms, vertical offsets −4..+4 cm. Diagnostic only.
//! `cargo run --release -p bb_game --example kidokoro_probe`
use bb_agents::pitcher::PitchIntent;
use bb_agents::swing::{Placement, apply_placement};
use bb_game::cage::Cage;
use bb_math::Vec3;
use bb_math::units::DEG;
use bb_observe::PitchType;
use bb_physics::contact::{BatPose, Detection, detect, resolve_contact};
use bb_world::pitch::pitch_flight;

fn az(v: Vec3) -> f64 { (-v.x).atan2(v.y) / DEG }

fn main() {
    let c = Cage::average();
    let uss = c.bat.profile.length() - c.bat.contact.ss_from_tip;
    let u_cm = c.bat.mass.u_cm;
    let rel = c.release(&PitchIntent { ty: PitchType::FourSeam, target_x: 0.0, target_z: 0.75 });
    let tr = pitch_flight(&c.env, rel);
    let plan = c.plan_perfect(rel, None).unwrap();
    let z = Vec3::new(0.0, 0.0, 1.0);
    println!("t ms | off cm | thH | thV | thImp | AD | face-AD | LA | dir | Kidokoro | dir-K | EV mph");
    let (mut n, mut sr, mut srr) = (0.0, 0.0, 0.0);
    let mut rows: Vec<(f64, f64, f64, f64)> = vec![];
    for ti in -4..=4 {
        for k in -8..=8 {
            let sw = apply_placement(&plan, &Placement { v_offset: k as f64 * 0.005, t_shift: ti as f64 * 0.003, ..Default::default() });
            let Detection::Contact(cp) = detect(&tr, &sw, &c.bat.profile, &c.env.ball) else { continue };
            let kk = sw.at(cp.t);
            let a = kk.axis;
            let th_h = a.y.atan2(a.x) / DEG;
            let th_v = -(a.z.asin()) / DEG;
            let h = a.cross(z) * (1.0 / a.cross(z).norm());
            let up = (z - a * z.dot(a)) * (1.0 / (z - a * z.dot(a)).norm());
            let th_imp = cp.n.dot(up).atan2(cp.n.dot(h).abs()) / DEG;
            let vss = kk.point_velocity(kk.point(uss), u_cm);
            let ad = az(vss);
            // face: horizontal direction of the bat-face normal at the ball's height (square to axis, level)
            let face = az(Vec3::new(-a.y, a.x, 0.0));
            let r = resolve_contact(&cp, &c.bat.profile, &c.bat.mass, &c.bat.contact, &c.env.ball);
            let s = r.ball_after;
            let la = s.v.z.atan2(s.v.x.hypot(s.v.y)) / DEG;
            let dir = az(s.v);
            let kid = 1.660 * th_h - 0.055 * th_v * th_imp + 7.583;
            let ev = s.v.norm() / 0.44704;
            if ev < 80.0 { continue }
            if ti == 0 && k == 0 {
                let vrel = cp.ball.v - kk.point_velocity(cp.ball.r - cp.n * c.env.ball.radius, u_cm);
                eprintln!("head-on row: n·axis {:.2}°, pitch az {:+.2}°, pitch descent {:.2}°, v_ss along axis {:+.2} m/s of {:.1}, AA {:.1}°, v_rel·axis {:+.2} m/s, v_rel az {:+.2}°",
                    cp.n.dot(a).asin() / DEG, az(cp.ball.v * -1.0), (-cp.ball.v.z).atan2(cp.ball.v.x.hypot(cp.ball.v.y)) / DEG,
                    vss.dot(a), vss.norm(), vss.z.atan2(vss.x.hypot(vss.y)) / DEG, vrel.dot(a), az(vrel * -1.0));
            }
            println!("{:+3} | {:+4.1} | {th_h:+5.1} | {th_v:4.1} | {th_imp:+5.1} | {ad:+5.1} | {:+5.1} | {la:+5.1} | {dir:+6.1} | {kid:+6.1} | {:+6.1} | {ev:5.1}",
                ti * 3, k as f64 * 0.5, face - ad, dir - kid);
            n += 1.0; sr += dir - kid; srr += (dir - kid) * (dir - kid);
            rows.push((th_h, th_v * th_imp, dir, la));
        }
    }
    let m = sr / n;
    println!("n {n}  mean dir-Kidokoro {m:+.1}  SD {:.1}", (srr / n - m * m).sqrt());
    // least squares dir = b1·thH + b2·(thV·thImp) + b0 on the sim's own rows
    let mut xtx = [[0.0f64; 3]; 3]; let mut xty = [0.0f64; 3];
    for &(x1, x2, y, _) in &rows { let x = [x1, x2, 1.0]; for i in 0..3 { xty[i] += x[i] * y; for j in 0..3 { xtx[i][j] += x[i] * x[j]; } } }
    // solve 3x3 by Cramer
    let det = |m: [[f64; 3]; 3]| m[0][0]*(m[1][1]*m[2][2]-m[1][2]*m[2][1]) - m[0][1]*(m[1][0]*m[2][2]-m[1][2]*m[2][0]) + m[0][2]*(m[1][0]*m[2][1]-m[1][1]*m[2][0]);
    let d = det(xtx);
    let mut b = [0.0; 3];
    for c in 0..3 { let mut mm = xtx; for r in 0..3 { mm[r][c] = xty[r]; } b[c] = det(mm) / d; }
    println!("sim fit: dir = {:.3}·thH {:+.4}·thV·thImp {:+.2}   (Kidokoro 1.660, −0.055, +7.58)", b[0], b[1], b[2]);
}
