//! Glancing contact in the cage: average RHB, middle four-seamer, on time and ±6 ms, the swing
//! moved up or down 0–7.5 cm from a square hit. Prints launch, direction (pull-positive) and
//! exit speed of each contact. Diagnostic only.
use bb_agents::pitcher::PitchIntent;
use bb_agents::swing::{Placement, apply_placement};
use bb_game::cage::Cage;
use bb_math::Vec3;
use bb_observe::PitchType;
use bb_physics::contact::{Detection, detect, resolve_contact};
use bb_world::pitch::pitch_flight;

fn main() {
    let c = Cage::average();
    let rel = c.release(&PitchIntent { ty: PitchType::FourSeam, target_x: 0.0, target_z: 0.75 });
    let tr = pitch_flight(&c.env, rel);
    let plan = c.plan_perfect(rel, None).unwrap();
    let az = |v: Vec3| (-v.x).atan2(v.y).to_degrees();
    println!("t ms | bat offset cm (+ = above) | LA | dir | EV mph | vy m/s");
    for ti in [-6, 0, 6] {
        for k in -15..=15 {
            let off = k as f64 * 0.005;
            let sw = apply_placement(&plan, &Placement { v_offset: off, t_shift: ti as f64 * 0.001, ..Default::default() });
            match detect(&tr, &sw, &c.bat.profile, &c.env.ball) {
                Detection::Contact(cp) => {
                    let s = resolve_contact(&cp, &c.bat.profile, &c.bat.mass, &c.bat.contact, &c.env.ball).ball_after;
                    let la = s.v.z.atan2(s.v.x.hypot(s.v.y)).to_degrees();
                    println!("{ti:+3} | {:+5.1} | {la:+6.1} | {:+7.1} | {:5.1} | {:+6.1}", off * 100.0, az(s.v), s.v.norm() / 0.44704, s.v.y);
                }
                Detection::Miss(_) => println!("{ti:+3} | {:+5.1} | miss", off * 100.0),
            }
        }
    }
}
