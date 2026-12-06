//! Throwaway: how far a pitch's movement really is from the batter's first-look picture of
//! its type, across and in height, from the model error he starts with and the pitcher's own
//! pitch-to-pitch spin noise.
use bb_agents::pitcher::{PitchIntent, plan_release};
use bb_game::pa::{Matchup, ModelError};
use bb_observe::Hand;
use bb_physics::flight::{Crossing, DT_PITCH, fly};
use bb_physics::pitch::launch;
fn main() {
    let mu = Matchup::for_hands(Hand::Right, Hand::Right);
    let (env, p, zone) = (&mu.env, &mu.pitcher, &mu.zone);
    let mid = 0.5 * (zone.bottom + zone.top);
    let e = ModelError::default();
    println!("type        movement of each 1-sigma error at the plate, cm (across, height): axis 15 deg | rate 8% | efficiency 0.08 | speed 0.6 | pitcher's own axis 3 deg, rate 2%   => total SD across, height");
    for a in &mu.arsenal {
        let plan = plan_release(env, p, &a.def, &PitchIntent { ty: a.def.ty, target_x: 0.0, target_z: mid }).expect("reachable");
        let at = |shape: &bb_physics::pitch::PitchShape| {
            let s = launch(plan.r, shape, plan.yaw, plan.elev);
            let tr = fly(env, s, 0.0, DT_PITCH, &[Crossing::YBelow(0.0)], 2.0);
            let l = tr.last();
            (l.s.r.x, l.s.r.z)
        };
        let base = at(&plan.shape);
        let mut parts = Vec::new();
        for k in 0..6 {
            let mut sh = plan.shape;
            match k {
                0 => sh.spin_axis_deg += e.spin_axis_deg,
                1 => sh.spin_rate *= 1.0 + e.spin_rate_rel,
                2 => sh.efficiency = (sh.efficiency + e.efficiency).clamp(0.05, 1.0),
                3 => sh.speed += e.speed,
                4 => sh.spin_axis_deg += 3.0,
                _ => sh.spin_rate *= 1.02,
            }
            let q = at(&sh);
            parts.push((100.0 * (q.0 - base.0), 100.0 * (q.1 - base.1)));
        }
        let tot = |f: fn(&(f64, f64)) -> f64, skip: usize| parts.iter().enumerate().filter(|(i, _)| *i != skip).map(|(_, q)| f(q) * f(q)).sum::<f64>().sqrt();
        let s: Vec<String> = parts.iter().map(|q| format!("{:+5.1} {:+5.1}", q.0, q.1)).collect();
        println!("{:10?}  {}   => {:.1}, {:.1}  (without speed: {:.1}, {:.1})", a.def.ty, s.join(" | "), tot(|q| q.0, 99), tot(|q| q.1, 99), tot(|q| q.0, 3), tot(|q| q.1, 3));
    }
}
