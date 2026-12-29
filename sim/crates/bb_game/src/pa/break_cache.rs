//! A repeated matchup (e.g. single pitches in the lab) can reuse all 15
//! trial flights per pitch type. Keep only the last set on this thread.
//! A scouting report can change in place, so compare values, never addresses.
use super::*;
use std::cell::RefCell;

#[derive(PartialEq)]
struct Inputs {
    air: [u64; 8],
    ball: [u64; 3],
    aero: [u64; 5],
    decay: Option<u64>,
    magnus: bool,
    error: Option<[u64; 4]>,
    pitches: Vec<[u64; 10]>,
}

impl Inputs {
    fn new(mu: &Matchup, sc: &Scouting) -> Self {
        // Include signed zeros and preserve the order of the arsenal.
        let FlightEnv {
            ball,
            aero,
            rho,
            wind,
            extra,
            unseen_spin,
        } = mu.env;
        let pitches = sc
            .types
            .iter()
            .map(|tm| {
                let Vec3 { x, y, z } = tm.release;
                let batter::BelievedPitch { shape, yaw, elev } = tm.believed;
                let bb_physics::pitch::PitchShape {
                    speed,
                    spin_rate,
                    spin_axis_deg,
                    efficiency,
                    gyro_sign,
                } = shape;
                [
                    x,
                    y,
                    z,
                    yaw,
                    elev,
                    speed,
                    spin_rate,
                    spin_axis_deg,
                    efficiency,
                    gyro_sign,
                ]
                .map(f64::to_bits)
            })
            .collect();
        Self {
            air: [
                rho,
                wind.x,
                wind.y,
                wind.z,
                extra.x,
                extra.y,
                extra.z,
                unseen_spin,
            ]
            .map(f64::to_bits),
            ball: [ball.mass, ball.radius, ball.inertia_factor].map(f64::to_bits),
            aero: [aero.cd0, aero.cdspin, aero.cl0, aero.cl1, aero.cl2].map(f64::to_bits),
            decay: aero.tau100.map(f64::to_bits),
            magnus: aero.magnus,
            error: mu.model_error.map(|e| {
                [e.spin_axis_deg, e.spin_rate_rel, e.efficiency, e.speed].map(f64::to_bits)
            }),
            pitches,
        }
    }
}

pub(super) fn get(mu: &Matchup, sc: &Scouting) -> Vec<batter::BreakDoubt> {
    thread_local! {
        static LAST: RefCell<Option<(Inputs, Vec<batter::BreakDoubt>)>> = const { RefCell::new(None) };
    }
    let inputs = Inputs::new(mu, sc);
    LAST.with_borrow_mut(|last| {
        if let Some((key, value)) = last
            && key == &inputs
        {
            return value.clone();
        }
        let value = compute_break_doubt(mu, sc);
        *last = Some((inputs, value.clone()));
        value
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_fresh_flights_as_the_matchup_changes() {
        let mut mu = Matchup::average();
        let mut sc = mu.scouting.clone();
        let check = |mu: &Matchup, sc: &Scouting| {
            let fresh = compute_break_doubt(mu, sc);
            assert_eq!(get(mu, sc), fresh);
            assert_eq!(get(mu, sc), fresh);
        };
        check(&mu, &sc);
        mu.env.wind.x = 2.0;
        check(&mu, &sc);
        mu.model_error = None;
        check(&mu, &sc);
        for tm in &mut sc.types {
            tm.believed.shape.speed *= 0.98;
        }
        check(&mu, &sc);
        sc.types.reverse();
        check(&mu, &sc);
    }
}
