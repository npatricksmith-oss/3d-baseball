//! The sim's collision met with the inputs of Shimura, Miyazawa & Yanai's finite-element impact
//! model (Int. J. Sport Health Sci. 16:180–190, 2018; Table 1; validated against 116 college
//! opposite-field hits, direction r = 0.865). Their §3.3: bat at horizontal angle −7°, vertical
//! angle 27°; line of impact 10°, 20°, 30° → ball direction −12°, −22°, −34° (pull positive).
//! Inputs: pitch 27.8 m/s, 5° down, 30 rps backspin; impact-point speed set from head speed
//! 32.7 m/s and swing angular velocity 2,500°/s; swing 4° up; roll about the long axis
//! 1,000°/s (sign not given: both shown). Diagnostic only.
//! `cargo run --release -p bb_game --example shimura_probe`
use bb_game::cage::Cage;
use bb_math::Vec3;
use bb_math::units::DEG;
use bb_physics::contact::{BatKinematics, ContactPoint, resolve_contact};
use bb_physics::flight::BallState;

fn az(v: Vec3) -> f64 { (-v.x).atan2(v.y) / DEG }
fn unit(v: Vec3) -> Vec3 { v * (1.0 / v.norm()) }

fn main() {
    let mut c = Cage::average();
    if let Ok(v) = std::env::var("ET") { let x: f64 = v.parse().unwrap(); c.bat.contact.e_t_lab = x; c.bat.contact.e_t_game = x; }
    if let Ok(v) = std::env::var("MU") { c.bat.contact.mu = v.parse().unwrap(); }
    println!("e_t lab/game {:.2}/{:.2}, mu {:.2}", c.bat.contact.e_t_lab, c.bat.contact.e_t_game, c.bat.contact.mu);
    let len = c.bat.profile.length();
    let uss = len - c.bat.contact.ss_from_tip;
    let u_cm = c.bat.mass.u_cm;
    let rb = c.env.ball.radius;
    let z = Vec3::new(0.0, 0.0, 1.0);
    let omega_sw = 2500.0 * DEG;
    let v_head = 32.7;
    // pivot so that the head moves at v_head: head is v_head/Ω from the pivot
    let pivot_u = len - v_head / omega_sw;
    let v_imp = omega_sw * (uss - pivot_u);
    println!("bat {:.3} m, sweet spot {:.3} m from knob, impact-point speed {:.1} m/s", len, uss, v_imp);
    println!("thH | thV | LOI | roll | dir | LA | EV m/s   (Shimura §3.3 at thH −7, thV 27: LOI 10 → −12, 20 → −22, 30 → −34)");
    for &(th_h, th_v) in &[(-7.0f64, 27.0f64), (-1.0, 27.0), (-7.0, 15.0), (-7.0, 40.0)] {
        for &loi in &[0.0f64, 5.0, 10.0, 20.0, 30.0] {
            for &roll in &[-1000.0f64, 0.0, 1000.0] {
                let (h, v) = (th_h * DEG, th_v * DEG);
                let a = Vec3::new(v.cos() * h.cos(), v.cos() * h.sin(), -v.sin());
                let p = unit(Vec3::new(-h.sin(), h.cos(), 0.0) - a * Vec3::new(-h.sin(), h.cos(), 0.0).dot(a));
                let up = unit(z - a * z.dot(a));
                // swing direction square to the axis, rising 4°
                let g = ((4.0 * DEG).sin() / up.z).asin();
                let s = p * g.cos() + up * g.sin();
                let n = p * (loi * DEG).cos() + up * (loi * DEG).sin();
                let k = unit(a.cross(s));
                let knob = Vec3::new(-0.4, 0.3, 0.9);
                let w_bat = k * omega_sw + a * (roll * DEG);
                let d = uss - u_cm;
                let v_cm = s * v_imp - (k * omega_sw).cross(a * d);
                let bat = BatKinematics { knob, axis: a, v_cm, omega: w_bat };
                let surf = bat.point(uss) + n * c.bat.profile.radius(uss);
                let ball = BallState {
                    r: surf + n * rb,
                    v: Vec3::new(0.0, -(5.0f64 * DEG).cos(), -(5.0f64 * DEG).sin()) * 27.8,
                    w: Vec3::new(-2.0 * core::f64::consts::PI * 30.0, 0.0, 0.0),
                };
                let cp = ContactPoint { t: 0.0, u: uss, n, ball, bat };
                let r = resolve_contact(&cp, &c.bat.profile, &c.bat.mass, &c.bat.contact, &c.env.ball);
                let o = r.ball_after;
                println!("{th_h:+4.0} | {th_v:3.0} | {loi:3.0} | {roll:+5.0} | {:+6.1} | {:+5.1} | {:4.1}",
                    az(o.v), o.v.z.atan2(o.v.x.hypot(o.v.y)) / DEG, o.v.norm());
            }
        }
    }
}
