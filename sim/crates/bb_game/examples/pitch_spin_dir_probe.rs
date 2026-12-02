//! Does the incoming pitch's spin move the batted ball's direction at square contact? Cage,
//! average RHB, middle four-seamer from an average RHP; the same pitch with its spin replaced
//! by pure backspin of the same rate, or none. On time, vertical offsets −3..+3 cm. Prints mean
//! direction minus the sweet spot's attack direction (pull-positive) by offset. Diagnostic only.
use bb_agents::pitcher::PitchIntent;
use bb_agents::swing::{Placement, apply_placement};
use bb_game::cage::Cage;
use bb_math::Vec3;
use bb_observe::PitchType;
use bb_physics::contact::{BatPose, Detection, detect, resolve_contact};
use bb_world::pitch::pitch_flight;

fn main() {
    let c = Cage::average();
    let uss = c.bat.profile.length() - c.bat.contact.ss_from_tip;
    let base = c.release(&PitchIntent { ty: PitchType::FourSeam, target_x: 0.0, target_z: 0.75 });
    let az = |v: Vec3| (-v.x).atan2(v.y).to_degrees();
    let w0 = base.w;
    let back = Vec3::new(-w0.norm(), 0.0, 0.0); // pitch moving −Y with backspin: ω ∥ −X
    println!("spin ω (rad/s): game {:?}", w0);
    for (name, w) in [("game spin", w0), ("pure backspin", back), ("no spin", Vec3::ZERO)] {
        let mut rel = base;
        rel.w = w;
        let tr = pitch_flight(&c.env, rel);
        let plan = c.plan_perfect(rel, None).unwrap();
        let mut row = String::new();
        for k in -6..=6 {
            let sw = apply_placement(&plan, &Placement { v_offset: k as f64 * 0.005, ..Default::default() });
            if let Detection::Contact(cp) = detect(&tr, &sw, &c.bat.profile, &c.env.ball) {
                let kk = sw.at(cp.t);
                let ad = az(kk.point_velocity(kk.point(uss), c.bat.mass.u_cm));
                let s = resolve_contact(&cp, &c.bat.profile, &c.bat.mass, &c.bat.contact, &c.env.ball).ball_after;
                let la = s.v.z.atan2(s.v.x.hypot(s.v.y)).to_degrees();
                row += &format!(" [{:+.1}cm LA{:+.0} d−AD {:+.1}]", k as f64 * 0.5, la, az(s.v) - ad);
            }
        }
        println!("{name:14}{row}");
    }
}
