//! Square contact in the cage: direction against launch angle when an on-time swing with the
//! barrel travelling straight up the middle meets the ball higher or lower on the bat. Statcast
//! (collision-targets note §8, |AD| ≤ 3°, both hands): +22.0° at 0–10° launch, +9.3° at
//! 10–25°, −1.5° at 25–35°, −13.2° at 35–50° (pull-positive spray). Average RHB, middle
//! four-seamer; vertical offsets −5..+5 cm.
//! `cargo run --release -p bb_game --example square_spray_probe`
use bb_agents::pitcher::PitchIntent;
use bb_agents::swing::{Placement, apply_placement};
use bb_game::cage::Cage;
use bb_math::Vec3;
use bb_math::units::DEG;
use bb_observe::PitchType;
use bb_physics::contact::{BatPose, Detection, detect, resolve_contact};
use bb_physics::flight::{Crossing, DT_BATTED, fly};
use bb_world::pitch::pitch_flight;

fn az(v: Vec3) -> f64 { (-v.x).atan2(v.y) / DEG }

fn main() {
    let c = Cage::average();
    let uss = c.bat.profile.length() - c.bat.contact.ss_from_tip;
    let u_cm = c.bat.mass.u_cm;
    let rel = c.release(&PitchIntent { ty: PitchType::FourSeam, target_x: 0.0, target_z: 0.75 });
    let tr = pitch_flight(&c.env, rel);
    let plan = c.plan_perfect(rel, None).unwrap();
    println!("offset cm | AD° | LA° | launch dir − AD | landing dir − AD | EV mph | backspin, sidespin(vert), rifle rpm");
    for k in -10..=10 {
        let d = k as f64 * 0.005;
        let sw = apply_placement(&plan, &Placement { v_offset: d, ..Default::default() });
        let Detection::Contact(cp) = detect(&tr, &sw, &c.bat.profile, &c.env.ball) else { println!("{:+5.1} miss", d * 100.0); continue };
        let kk = sw.at(cp.t);
        let ad = az(kk.point_velocity(kk.point(uss), u_cm));
        let r = resolve_contact(&cp, &c.bat.profile, &c.bat.mass, &c.bat.contact, &c.env.ball);
        let s = r.ball_after;
        let la = s.v.z.atan2(s.v.x.hypot(s.v.y)) / DEG;
        let f = fly(&c.env, s, cp.t, DT_BATTED, &[Crossing::ZBelow(0.0)], 15.0);
        let land = f.last().s.r;
        let vh = Vec3::new(s.v.x, s.v.y, 0.0) * (1.0 / s.v.x.hypot(s.v.y));
        let side = Vec3::new(0.0, 0.0, 1.0).cross(vh);
        let rpm = 60.0 / (2.0 * core::f64::consts::PI);
        println!("{:+5.1} | {ad:+5.1} | {la:+6.1} | {:+6.1} | {:+6.1} | {:5.1} | {:6.0} {:6.0} {:6.0}",
            d * 100.0, az(s.v) - ad, az(land) - ad, s.v.norm() / 0.44704, s.w.dot(side) * rpm, s.w.z * rpm, s.w.dot(vh) * rpm);
    }
}
