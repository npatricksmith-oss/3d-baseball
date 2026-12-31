//! Plan from the read, then follow the same time-indexed motion with or
//! without recording. See docs/first-base.md for the estimates in this drill.
use super::{BAG_TOP, FielderAttrs, POCKET, Pose, Skeleton, bag_gap, ease, first_true};
use bb_math::{Vec3, m, units::DEG};

/// Foot support and base contact are different observations. A toe can
/// touch first while the other leg is still supporting all the weight.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Support {
    pub phase: &'static str,
    pub rear_planted: bool,
    pub lead_planted: bool,
    /// Estimated fraction of body weight supported by the glove-side leg.
    pub lead_load: f64,
}

#[derive(Clone, Copy)]
struct Plant {
    pose: Pose,
    lean: f64,
}

impl Plant {
    fn hips(self) -> Vec3 {
        self.pose.throwing.hip.lerp(self.pose.receiving.hip, 0.5)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Foot {
    Rear,
    Lead,
    Neither,
}

impl Foot {
    fn load(self, p: Plant) -> f64 {
        match self {
            Self::Lead => p.pose.lead_load(),
            Self::Rear => 1.0 - p.pose.lead_load(),
            Self::Neither => 0.0,
        }
    }
}

#[derive(Clone, Copy)]
struct Stride {
    from: Plant,
    to: Plant,
    foot: Foot,
    lift: f64,
    land: f64,
    start: f64,
    duration: f64,
    returning: bool,
}

// Provisional rate limits [E], sampled on the actual fixed-length pose path.
const KNEE_RATE: f64 = 720.0 * DEG;
const ELBOW_RATE: f64 = 1000.0 * DEG;
const SHOE_SPEED: f64 = 5.5;
// Short peaks close to full extension can fall between playback samples.
// Check the path independently of playback and leave a 5% time margin.
const SEGMENTS: u32 = 256;
const RELOAD_S: f64 = 0.06;

fn hinge(a: Vec3, b: Vec3, c: Vec3) -> f64 {
    let (u, v) = (b - a, c - b);
    m::atan2(u.cross(v).norm(), u.dot(v))
}

fn angles(p: Pose) -> [f64; 4] {
    let a = p.throwing;
    let b = p.receiving;
    [
        hinge(a.hip, a.knee, a.ankle),
        hinge(b.hip, b.knee, b.ankle),
        hinge(a.shoulder, a.elbow, a.wrist),
        hinge(b.shoulder, b.elbow, b.wrist),
    ]
}

fn swing(a: Vec3, b: Vec3, u: f64) -> Vec3 {
    if a == b || u <= 0.0 {
        return a;
    }
    if u >= 1.0 {
        return b;
    }
    // Lift before moving sideways and clear the side of the raised bag.
    let mut p = a.lerp(b, ease((u - 0.12) / 0.76));
    let high = a.z.max(b.z) + (0.30 * (a.y - b.y).abs()).min(0.10);
    p.z = if u < 0.5 {
        a.z + (high - a.z) * ease(2.0 * u)
    } else {
        b.z + (high - b.z) * ease(2.0 - 2.0 * u)
    };
    p
}

impl Stride {
    fn new(
        body: &Skeleton,
        player: &FielderAttrs,
        start: f64,
        from: Plant,
        to: Plant,
    ) -> Option<Self> {
        let rear = to.pose.throwing.sole - from.pose.throwing.sole;
        let lead = to.pose.receiving.sole - from.pose.receiving.sole;
        let foot = match (rear != Vec3::ZERO, lead != Vec3::ZERO) {
            (true, false) => Foot::Rear,
            (false, true) => Foot::Lead,
            (false, false) => Foot::Neither,
            (true, true) => return None,
        };
        // Allow more double support to unload a heavily loaded shoe and
        // again to take the weight after landing [E]. Fractions of a stride.
        let lift = 0.05 + 0.2 * foot.load(from);
        let land = 0.95 - 0.2 * foot.load(to);
        let mut step = Self {
            from,
            to,
            foot,
            lift,
            land,
            start,
            duration: 0.0,
            returning: false,
        };

        // For a cubic transfer of the mass center over d, peak speed and
        // acceleration are 1.5 d/T and 6 d/T². a_lat is the player's lateral
        // force per unit body mass. The shoe swings only while unloaded.
        let distance = (to.pose.center_of_mass() - from.pose.center_of_mass())
            .y
            .abs();
        let mut duration = m::sqrt(6.0 * distance / player.a_lat)
            .max(1.5 * distance / player.speed)
            .max(1.5 * (rear + lead).y.abs() / (SHOE_SPEED * 0.76 * (land - lift)))
            .max(0.20);
        let mut previous = angles(from.pose);
        for i in 1..=SEGMENTS {
            let next = angles(step.pose(body, f64::from(i) / f64::from(SEGMENTS))?);
            for j in 0..4 {
                let rate = if j < 2 { KNEE_RATE } else { ELBOW_RATE };
                duration =
                    duration.max(1.05 * (next[j] - previous[j]).abs() * f64::from(SEGMENTS) / rate);
            }
            previous = next;
        }
        step.duration = duration;
        Some(step)
    }

    fn end(&self) -> f64 {
        self.start + self.duration
    }

    fn progress(&self, t: f64) -> f64 {
        if t == self.start + self.duration * self.land {
            return self.land;
        }
        if t >= self.end() {
            return 1.0;
        }
        ((t - self.start) / self.duration).clamp(0.0, 1.0)
    }

    fn pose(&self, body: &Skeleton, u: f64) -> Option<Pose> {
        if u <= 0.0 {
            return Some(self.from.pose);
        }
        if u >= 1.0 {
            return Some(self.to.pose);
        }
        let (a, b) = (self.from.pose, self.to.pose);
        let travel = ease(u);
        let airborne = (u - self.lift) / (self.land - self.lift);
        let rear = swing(a.throwing.sole, b.throwing.sole, airborne);
        let lead = swing(a.receiving.sole, b.receiving.sole, airborne);
        let lean = self.from.lean + (self.to.lean - self.from.lean) * travel;
        let aim = a.pocket.lerp(b.pocket, travel);
        // The pelvis advances through push-off and braking even with both
        // feet down. Compensate for mass displaced by the swinging limbs.
        let center = a.center_of_mass().lerp(b.center_of_mass(), travel);
        let mut hips = self.from.hips().lerp(self.to.hips(), travel);
        // Flex through the step so the reaching knee does not lock just
        // before touchdown. Dip scales with stride length and has zero
        // slope at both plants [E].
        let stride = (a.throwing.sole.y - b.throwing.sole.y).abs()
            + (a.receiving.sole.y - b.receiving.sole.y).abs();
        let flex = 4.0 * u * (1.0 - u);
        hips.z -= 0.16 * stride * flex * flex;
        let mut pose = body.receive_at(rear, lead, lean, aim, hips)?;
        for _ in 0..3 {
            hips.y += center.y - pose.center_of_mass().y;
            pose = body.receive_at(rear, lead, lean, aim, hips)?;
        }
        Some(pose)
    }

    fn support(&self, u: f64) -> Support {
        let (a, b) = (self.from.pose.lead_load(), self.to.pose.lead_load());
        let single = if self.foot == Foot::Rear { 1.0 } else { 0.0 };
        let (phase, lead_load) = if self.foot == Foot::Neither {
            ("Reach", a + (b - a) * ease(u))
        } else if u <= self.lift {
            ("Push off", a + (single - a) * ease(u / self.lift))
        } else if u >= self.land {
            (
                "Brake",
                single + (b - single) * ease((u - self.land) / (1.0 - self.land)),
            )
        } else if self.returning {
            ("Return", single)
        } else if self.foot == Foot::Rear {
            ("Shuffle", single)
        } else {
            ("Step out", single)
        };
        let swinging = u > self.lift && u < self.land;
        Support {
            phase,
            lead_load,
            rear_planted: !swinging || self.foot != Foot::Rear,
            lead_planted: !swinging || self.foot != Foot::Lead,
        }
    }

    fn back(self, start: f64) -> Self {
        Self {
            from: self.to,
            to: self.from,
            start,
            lift: 1.0 - self.land,
            land: 1.0 - self.lift,
            returning: true,
            ..self
        }
    }
}

pub(super) struct Motion {
    pub(super) body: Skeleton,
    steps: Vec<Stride>,
}

impl Motion {
    pub(super) fn new(body: Skeleton, target: Vec3, player: &FielderAttrs) -> Option<Self> {
        if !(1.0..=15.0).contains(&player.a_lat) || !(1.0..=15.0).contains(&player.speed) {
            return None;
        }
        let h = body.height();
        let y = body.lateral();
        let reach = |d: f64| ((target.dot(y) - d - 0.34 * h) / (0.65 * h)).clamp(0.0, 1.0);
        let pivot = -Vec3::X * 0.145 + y * 0.10;
        let rear = pivot + Vec3::Z * BAG_TOP;
        let lead = |d| y * (d + h * (0.29 + 0.45 * reach(d))) - Vec3::X * 0.19;
        let lead0 = y * (0.29 * h) - Vec3::X * 0.19;
        let ready = y * (0.28 * h) + Vec3::new(-0.46, 0.0, 0.69 * h);
        let initial = Plant {
            pose: body.receive(rear, lead0, 0.0, ready)?,
            lean: 0.0,
        };
        let plant = |a, b, lean| -> Option<Plant> {
            Some(Plant {
                pose: body.receive(a, b, lean, target)?,
                lean,
            })
        };
        let lean = 30.0 * DEG * reach(0.0);
        let first = plant(rear, lead(0.0), lean)?;
        let mut steps = vec![Stride::new(&body, player, player.reaction, initial, first)?];
        // Choose using only the player's read and his attainable reach.
        let short = (target - first.pose.pocket).dot(y);
        if short > POCKET {
            let d = (short + 0.12).clamp(0.35 * h, 0.56 * h);
            let shifted = pivot + y * d;
            let gathered = plant(shifted, lead(0.0), lean)?;
            steps.push(Stride::new(&body, player, steps[0].end(), first, gathered)?);
            // If the read is already in reach with weight on both feet,
            // stop here. Otherwise open the stance once more.
            if (target - gathered.pose.pocket).norm() > POCKET || gathered.pose.lead_load() >= 1.0 {
                let last = plant(shifted, lead(d), 30.0 * DEG * reach(d))?;
                steps.push(Stride::new(&body, player, steps[1].end(), gathered, last)?);
            }
        }
        Some(Self { body, steps })
    }

    /// Finish the current plant, brake, then push in the other direction.
    /// A ball caught during a step cannot reverse that step in midair.
    pub(super) fn finish(&mut self, crossing: f64, control: Option<f64>) {
        // Let a committed stride finish even on a miss. Do not begin a
        // fresh step toward an intercept that has already passed.
        self.steps.retain(|s| s.start < control.unwrap_or(crossing));
        let Some(control) = control else {
            return;
        };
        let mut start = self.end().max(control) + RELOAD_S;
        for i in (0..self.steps.len()).rev() {
            let back = self.steps[i].back(start);
            start = back.end();
            self.steps.push(back);
        }
    }

    pub(super) fn end(&self) -> f64 {
        self.steps.last().expect("initial reach").end()
    }

    fn current(&self, t: f64) -> &Stride {
        self.steps
            .iter()
            .rev()
            .find(|s| t >= s.start)
            .unwrap_or(&self.steps[0])
    }

    pub(super) fn pose(&self, t: f64) -> Option<Pose> {
        let step = self.current(t);
        step.pose(&self.body, step.progress(t))
    }

    pub(super) fn support(&self, t: f64) -> Support {
        let step = self.current(t);
        let mut status = step.support(step.progress(t));
        if t < step.start {
            status.phase = "Ready";
        }
        if t >= step.end() {
            status.phase = "Set";
        }
        status
    }

    pub(super) fn events(&self) -> impl Iterator<Item = (f64, &'static str)> + '_ {
        self.steps
            .iter()
            .filter(|s| s.foot != Foot::Neither)
            .map(|s| {
                let label = if s.foot == Foot::Rear {
                    "Rear foot plants"
                } else {
                    "Lead foot plants"
                };
                (s.start + s.duration * s.land, label)
            })
    }

    pub(super) fn gap(&self, pose: &Pose) -> f64 {
        let along = self.body.lateral().y < 0.0;
        [pose.throwing.sole, pose.receiving.sole]
            .into_iter()
            .map(|p| bag_gap(p, self.body.sole_length(), along))
            .fold(f64::INFINITY, f64::min)
    }

    pub(super) fn on_bag(&self, pose: &Pose) -> bool {
        self.gap(pose) == 0.0
    }

    /// Each stride moves at most one shoe, with fixed plants at either
    /// end. In this drill only the pivot foot can leave or regain first.
    pub(super) fn bag_contacts(&self) -> (Option<f64>, Option<f64>) {
        let (mut leave, mut back) = (None, None);
        for step in &self.steps {
            let on = self.on_bag(&step.to.pose);
            if self.on_bag(&step.from.pose) == on {
                continue;
            }
            if on {
                // The sole descends onto the bag at the end of its swing.
                back = Some(step.start + step.duration * step.land);
            } else {
                leave = Some(first_true(step.start, step.end(), |t| {
                    self.pose(t).is_some_and(|p| !self.on_bag(&p))
                }));
            }
        }
        (leave, back)
    }
}

#[cfg(test)]
mod tests;
