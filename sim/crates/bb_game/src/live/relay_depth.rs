//! From how deep an outfielder's throw goes to a relay man (agent-models §5.7; #153). Up to
//! there one long throw through the cutoff man, who stands about 45 ft from the plate, gets the
//! ball home sooner; from deeper, two shorter throws do. How deep that is depends on the arm,
//! which teammates know as well as the runners do (scouting).
use super::*;

/// Arms the depths are worked out for, m/s: past both ends of any real outfielder's.
const ARMS: (i32, i32) = (24, 52);
/// Depths looked at, m.
const DEPTHS: (f64, f64) = (RELAY_FROM_M, 125.0);

/// The least distance from home at which the throw home goes to a relay man, for an outfielder
/// of arm `arm` m/s: the holder's own rule for the route (`throw_race`), with a league-typical
/// relay man and accuracy, standing where the convention puts him. Each route's time, and what
/// its throws are likely to miss by, by the tables the players already use; from deep the relay
/// is taken when the two are within one race spread. A learned convention, so in calm air.
pub(super) fn relay_depth_m(arm: f64) -> f64 {
    static BY_ARM: std::sync::OnceLock<Vec<f64>> = std::sync::OnceLock::new();
    let depths = BY_ARM.get_or_init(|| (ARMS.0..=ARMS.1).map(|v| work_out(f64::from(v))).collect());
    let at = (arm - f64::from(ARMS.0)).clamp(0.0, (depths.len() - 1) as f64);
    let i = (at as usize).min(depths.len() - 2);
    depths[i] + (depths[i + 1] - depths[i]) * (at - i as f64)
}

fn work_out(arm: f64) -> f64 {
    let v = THROW_EFFORT * arm;
    let (of, inf) = (
        FielderAttrs::average(7).arm_sigma,
        FielderAttrs::average(5).arm_sigma,
    );
    let relay_is_better = |d: f64| {
        let on = cut_spot(d);
        let through = direct_time(v, d, Cut::Through) + miss_cost_s(d, of);
        let relay = throw_time(v, d - on)
            + throwing::RELAY_S_50
            + typical_throw_on_time(on, 4)
            + miss_cost_s(d - on, of)
            + miss_cost_s(on, inf);
        relay < through + RACE_SIGMA_S
    };
    let step = 0.25;
    let n = ((DEPTHS.1 - DEPTHS.0) / step) as usize;
    (0..=n)
        .map(|i| DEPTHS.0 + step * i as f64)
        .find(|&d| relay_is_better(d))
        .unwrap_or(DEPTHS.1)
}

impl Sim<'_> {
    /// How deep the relay man goes out from for a ball being fielded at `from`: by the arm of the
    /// man who has it, or is known to be going for it, else of the outfielder whose spot is
    /// nearest. While the ball has not come down, the man already known to be out for the throw
    /// home, the corner man or the relay man, keeps the job through `PAST_OF_M` either way: the
    /// two do not trade it as the outfielder steps to the catch, the new man then late.
    pub(super) fn relay_depth_at(&self, from: Vec3) -> f64 {
        let by = match self.ball {
            Ball::Held { by } => Some(by),
            Ball::Free { .. } => self.lead(),
            Ball::Thrown { .. } => None,
        };
        let by = by
            .filter(|&i| i >= 6)
            .unwrap_or_else(|| self.outfielder_nearest(from));
        let out = |men: [usize; 2]| men.iter().any(|&j| self.known_job(j).0 == Role::Relay(4));
        let keep = match (out([2, 4]), out([3, 5])) {
            _ if self.first_down_pt().is_some() => 0.0,
            (true, false) => PAST_OF_M,
            (false, true) => -PAST_OF_M,
            _ => 0.0,
        };
        relay_depth_m(self.f[by].a.arm) + keep
    }

    /// The outfielder whose pre-pitch spot is nearest `p`.
    pub(super) fn outfielder_nearest(&self, p: Vec3) -> usize {
        (6..9)
            .min_by(|&a, &c| {
                (self.home[a] - p)
                    .norm()
                    .total_cmp(&(self.home[c] - p).norm())
            })
            .expect("three outfielders")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stronger_arm_throws_through_the_cutoff_man_from_deeper() {
        let depth = |mph: f64| relay_depth_m(bb_math::units::mph_to_mps(mph));
        for mph in 70..100 {
            let (a, b) = (depth(f64::from(mph)), depth(f64::from(mph + 1)));
            assert!(b > a, "{mph} mph: {a:.1} m, one more: {b:.1} m");
        }
        // The owner's write-up: a relay man from about 280 ft (docs/baseball-throw.md).
        for of in 6..9 {
            let ft = relay_depth_m(FielderAttrs::average(of).arm) / 0.3048;
            assert!(
                (255.0..=300.0).contains(&ft),
                "average man at {}: {ft:.0} ft",
                of + 1
            );
        }
    }
}
