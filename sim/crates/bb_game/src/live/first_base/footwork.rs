//! Plan from the read, then follow the same time-indexed motion with or
//! without recording. See docs/first-base.md for the estimates in this drill.
mod line;
use super::impact::{ACROSS, ALONG, Response};
use super::{
    BAG_TOP, FielderAttrs, HALF_BAG, POCKET, Pose, SHOE_WIDTH, Setup, Skeleton, bag_gap, ease,
    first_true,
};
use bb_math::{Vec3, m, units::DEG};
pub use line::Read;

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
    forward: f64,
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
    tap: Option<(f64, f64)>,
    lift: f64,
    land: f64,
    start: f64,
    duration: f64,
    returning: bool,
    around_pivot: bool,
    charge: bool,
}

// Provisional rate limits [E], sampled on the actual fixed-length pose path.
const KNEE_RATE: f64 = 720.0 * DEG;
const ELBOW_RATE: f64 = 1000.0 * DEG;
pub(super) const SHOE_SPEED: f64 = 5.5;
// Short peaks close to full extension can fall between playback samples.
// Check the path independently of playback and leave a 5% time margin.
const SEGMENTS: u32 = 256;
const RELOAD_S: f64 = 0.06;
const MIN_STEP_S: f64 = 0.20;
// Aim to receive during the last part of the plant, before coming to rest.
const RECEIVE_PROGRESS: f64 = 0.94;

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

fn ground_distance(delta: Vec3) -> f64 {
    delta.reject(Vec3::Z).norm()
}

fn swing(a: Vec3, b: Vec3, u: f64, clearance: f64) -> Vec3 {
    if a == b || u <= 0.0 {
        return a;
    }
    if u >= 1.0 {
        return b;
    }
    // Lift before moving sideways and clear the side of the raised bag.
    let mut p = a.lerp(b, ease((u - 0.12) / 0.76));
    let high = a.z.max(b.z) + (0.30 * ground_distance(a - b)).min(clearance);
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
        returning: bool,
    ) -> Option<Self> {
        let rear = to.pose.throwing.sole - from.pose.throwing.sole;
        let lead = to.pose.receiving.sole - from.pose.receiving.sole;
        let foot = if lead != Vec3::ZERO {
            Foot::Lead
        } else if rear != Vec3::ZERO {
            Foot::Rear
        } else {
            Foot::Neither
        };
        // Allow more double support to unload a heavily loaded shoe and
        // again to take the weight after landing [E]. Fractions of a stride.
        // A replacement step is one continuous transfer. The pivot shoe
        // taps the inside edge before the glove-side shoe can lift. Divide
        // swing time by travel and leave both soles down for the exchange.
        let exchange = rear != Vec3::ZERO && lead != Vec3::ZERO;
        // For the receiving stride, land late so the glove and lead
        // foot approach the throw together. A shuffle needs more time
        // on both feet to brake and change support.
        // Both feet moving to the dirt form the two-step charge. The
        // ordinary exchange puts the rear sole on top of the bag.
        let charge = exchange && to.pose.throwing.sole.z == 0.;
        let land = if charge {
            0.96
        } else if lead.x < 0.0 || lead.dot(body.lateral()) > 0.0 {
            0.99 - 0.08 * foot.load(to)
        } else {
            0.95 - 0.20 * foot.load(to)
        };
        // An interrupted swing already unloaded this foot. Include that
        // fact when timing the hinges and shoe on the replacement path.
        let airborne = match foot {
            Foot::Rear => from.pose.throwing.sole.z > 0.0 && from.pose.throwing.sole.z != BAG_TOP,
            Foot::Lead => from.pose.receiving.sole.z > 0.0,
            Foot::Neither => false,
        };
        let (tap, lift) = if airborne {
            (None, 0.0)
        } else if charge {
            (Some((0.045, 0.355)), 0.39)
        } else if exchange {
            let share = ground_distance(rear) / (ground_distance(rear) + ground_distance(lead));
            let up = 0.05 + 0.10 * Foot::Rear.load(from);
            let down = up + share.clamp(0.24, 0.55) * (land - up - 0.08);
            (Some((up, down)), down + 0.08)
        } else {
            (None, 0.05 + 0.2 * foot.load(from))
        };
        // A checked stride can reverse across a planted pivot. Get the
        // toe clear lengthwise before bringing the foot into the infield.
        let pivot = from.pose.throwing.sole;
        let around_pivot = returning
            && foot == Foot::Lead
            && !exchange
            && body.lateral().y < 0.
            && (from.pose.receiving.sole - pivot).dot(ALONG).abs() < body.sole_length()
            && (from.pose.receiving.sole - pivot).dot(ACROSS) >= SHOE_WIDTH
            && (to.pose.receiving.sole - pivot).dot(ACROSS) < 0.;
        let mut step = Self {
            charge,
            around_pivot,
            from,
            to,
            foot,
            tap,
            lift,
            land,
            start,
            duration: 0.0,
            returning,
        };

        // For a cubic transfer of the mass center over d, peak speed and
        // acceleration are 1.5 d/T and 6 d/T². a_lat is the player's lateral
        // force per unit body mass. A running charge accelerates for
        // half its time and brakes for half, giving peaks 2d/T and 4d/T².
        // The shoe swings only while unloaded.
        let distance = ground_distance(to.pose.center_of_mass() - from.pose.center_of_mass());
        let (up, down) = tap.unwrap_or((lift, land));
        let shoe_speed = if charge { player.speed } else { SHOE_SPEED };
        let shoe_time = |delta, swing| 1.5 * ground_distance(delta) / (shoe_speed * 0.76 * swing);
        let (accel, peak) = if charge { (4., 2.) } else { (6., 1.5) };
        let mut duration = m::sqrt(accel * distance / player.a_lat)
            .max(peak * distance / player.speed)
            .max(shoe_time(rear, down - up))
            .max(shoe_time(lead, land - lift))
            .max(MIN_STEP_S);
        if around_pivot {
            duration = duration.max(
                1.5 * lead.dot(ALONG).abs().max(lead.dot(ACROSS).abs())
                    / (SHOE_SPEED * 0.38 * (land - lift)),
            );
        }
        let mut previous = angles(from.pose);
        for i in 1..=SEGMENTS {
            let next = angles(step.pose(body, f64::from(i) / f64::from(SEGMENTS))?);
            // A hinge can reach its extension limit partway through a
            // sample. Resolve that short interval before budgeting time.
            let near_limit = (0..4).any(|j| {
                next[j].min(previous[j]) < 6.0 * DEG && (next[j] - previous[j]).abs() > 1e-6
            });
            let parts = if near_limit { 64 } else { 1 };
            let samples = f64::from(SEGMENTS * parts);
            for part in 1..=parts {
                let current = if part == parts {
                    next
                } else {
                    let u = f64::from((i - 1) * parts + part) / samples;
                    angles(step.pose(body, u)?)
                };
                for j in 0..4 {
                    let rate = if j < 2 { KNEE_RATE } else { ELBOW_RATE };
                    duration =
                        duration.max(1.05 * (current[j] - previous[j]).abs() * samples / rate);
                }
                previous = current;
            }
        }
        step.duration = duration;
        Some(step)
    }

    fn end(&self) -> f64 {
        self.start + self.duration
    }

    fn progress(&self, t: f64) -> f64 {
        for (up, down) in [self.tap, Some((self.lift, self.land))]
            .into_iter()
            .flatten()
        {
            if t == self.start + self.duration * up {
                return up;
            }
            if t == self.start + self.duration * down {
                return down;
            }
        }
        if t >= self.end() {
            return 1.0;
        }
        ((t - self.start) / self.duration).clamp(0.0, 1.0)
    }

    fn soles(&self, u: f64) -> [Vec3; 2] {
        let (a, b) = (self.from.pose, self.to.pose);
        let airborne = (u - self.lift) / (self.land - self.lift);
        let (up, down) = self.tap.unwrap_or((self.lift, self.land));
        // The short tap only has to clear the lip. A full shuffle
        // travels farther over the bag, including on the way back.
        let clearance = if self.tap.is_some() { 0.045 } else { 0.10 };
        let rear = swing(
            a.throwing.sole,
            b.throwing.sole,
            (u - up) / (down - up),
            clearance,
        );
        let mut lead = swing(a.receiving.sole, b.receiving.sole, airborne, 0.10);
        if self.around_pivot && airborne > 0. && airborne < 1. {
            let from = a.receiving.sole;
            let d = b.receiving.sole - from;
            lead = from.reject(Vec3::Z)
                + ALONG * (d.dot(ALONG) * ease((airborne - 0.12) / 0.38))
                + ACROSS * (d.dot(ACROSS) * ease((airborne - 0.50) / 0.38))
                + Vec3::Z * lead.z;
        }
        [rear, lead]
    }

    fn pose(&self, body: &Skeleton, u: f64) -> Option<Pose> {
        if u <= 0.0 {
            return Some(self.from.pose);
        }
        if u >= 1.0 {
            return Some(self.to.pose);
        }
        let (a, b) = (self.from.pose, self.to.pose);
        let travel = if self.charge {
            if u < 0.5 {
                2. * u * u
            } else {
                1. - 2. * (1. - u) * (1. - u)
            }
        } else {
            ease(u)
        };
        let [rear, lead] = self.soles(u);
        let forward = self.from.forward + (self.to.forward - self.from.forward) * travel;
        let lean = self.from.lean + (self.to.lean - self.from.lean) * travel;
        let aim = a.pocket.lerp(b.pocket, travel);
        // The pelvis advances through push-off and braking even with both
        // feet down. Compensate for mass displaced by the swinging limbs.
        let center = a.center_of_mass().lerp(b.center_of_mass(), travel);
        let mut hips = self.from.hips().lerp(self.to.hips(), travel);
        // Flex through the step so the reaching knee does not lock just
        // before touchdown. Dip scales with stride length and has zero
        // slope at both plants [E].
        let stride = ground_distance(a.throwing.sole - b.throwing.sole)
            .max(ground_distance(a.receiving.sole - b.receiving.sole));
        let flex = 4.0 * u * (1.0 - u);
        hips.z -= if self.charge { 0.08 } else { 0.16 } * stride * flex * flex;
        let mut pose = body.receive_at(rear, lead, lean, forward, aim, hips)?;
        for _ in 0..3 {
            hips += (center - pose.center_of_mass()).reject(Vec3::Z);
            pose = body.receive_at(rear, lead, lean, forward, aim, hips)?;
        }
        Some(pose)
    }

    fn support(&self, u: f64) -> Support {
        let (a, b) = (self.from.pose.lead_load(), self.to.pose.lead_load());
        if let Some((up, down)) = self.tap.filter(|_| u <= self.lift) {
            let (phase, lead_load) = if u <= up {
                ("Load", a + (1.0 - a) * ease(u / up))
            } else if u < down {
                ("Pivot", 1.0)
            } else {
                ("Transfer", 1.0 - ease((u - down) / (self.lift - down)))
            };
            return Support {
                phase,
                lead_load,
                rear_planted: u <= up || u >= down,
                lead_planted: true,
            };
        }
        let single = if self.foot == Foot::Rear { 1.0 } else { 0.0 };
        let (phase, lead_load) = if self.foot == Foot::Neither {
            ("Track", a + (b - a) * ease(u))
        } else if u <= self.lift && self.lift > 0. {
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
        let swinging = (u > self.lift || self.lift == 0.) && u < self.land;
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

fn extension(height: f64, width: f64) -> f64 {
    ((width - 0.34 * height) / (0.65 * height)).clamp(0.0, 1.0)
}

// Trade forward travel for lateral travel as the throw moves away.
// A straddling player can replace toward the lead heel after the read.
fn stance(body: &Skeleton, width: f64, setup: Setup, forward: bool) -> (Vec3, Vec3, f64) {
    let h = body.height();
    let y = body.lateral();
    let side = extension(h, width);
    let adjust = if setup == Setup::Straddle { side } else { 0.0 };
    let toe = (y - Vec3::X).normalized();
    let across = (-Vec3::X - y).normalized();
    let rear =
        toe * (0.115 + 0.145 * adjust) + across * (0.185 - 0.065 * adjust) + Vec3::Z * BAG_TOP;
    // If the predicted flight is too high or wide for a forward lunge,
    // stand taller and leave room to shuffle sideways.
    let (x, pitch) = if forward {
        let ahead = m::cos(side * 90.0 * DEG);
        let x = super::RECEIVE_X + (rear.x - h * 0.57 - super::RECEIVE_X) * ahead;
        (x, 19.0 * DEG * ahead)
    } else {
        (super::RECEIVE_X - h * 0.15 * (1.0 - side), 0.0)
    };
    let lead = y * (h * (0.12 + 0.60 * side)) + Vec3::X * x;
    (rear, lead, pitch)
}

/// Estimate the earliest comfortable reach on the *perceived* flight.
/// Keep room to flex the elbow. If the lateral or vertical demand uses
/// all the reach, the regular wide-throw plan can still step off first.
pub(super) fn arrival(
    body: &Skeleton,
    predicted: &super::Trajectory,
    read: f64,
    setup: Setup,
) -> Option<f64> {
    let nominal = first_true(read, predicted.last().t, |t| {
        predicted.at(t).0.x >= super::RECEIVE_X
    });
    let at = predicted.at(nominal).0;
    let width = at.dot(body.lateral());
    let lateral = extension(body.height(), width);
    let (rear, lead, forward) = stance(body, width, setup, true);
    let pose = body.reach(rear, lead, lateral * 30.0 * DEG, forward, at)?;
    let shoulder = pose.receiving.shoulder;
    let limit = body.pocket_reach() * 0.95;
    let in_reach = |t| (predicted.at(t).0 - shoulder).norm() <= limit;
    let nearest = first_true(read, nominal, |t| predicted.at(t).0.x >= shoulder.x);
    if !in_reach(nearest) {
        return Some(nominal);
    }
    Some(first_true(read, nearest, in_reach))
}

#[derive(Clone, Copy, PartialEq)]
enum Route {
    Hold,
    Shuffle,
    OriginalDrill,
}

#[derive(Clone)]
pub(super) struct Motion {
    pub read: Read,
    pub line: Option<f64>,
    pub glove_contact: Option<super::tag::Touch>,
    pub swipe: Option<f64>,
    pub(super) response: Option<Response>,
    pub(super) body: Skeleton,
    steps: Vec<Stride>,
}

impl Motion {
    pub(super) fn new(
        body: Skeleton,
        target: Vec3,
        arrival: f64,
        player: &FielderAttrs,
        setup: Setup,
    ) -> Option<Self> {
        Self::plan(body, target, arrival, player, setup, Route::OriginalDrill)
    }

    // The control drills keep the original lateral estimate. During a
    // read the receiver explicitly evaluates the planted and free routes.
    fn plan(
        body: Skeleton,
        target: Vec3,
        arrival: f64,
        player: &FielderAttrs,
        setup: Setup,
        route: Route,
    ) -> Option<Self> {
        if !(1.0..=15.0).contains(&player.a_lat) || !(1.0..=15.0).contains(&player.speed) {
            return None;
        }
        let h = body.height();
        let y = body.lateral();
        let width = target.dot(y);
        let reach = |d| extension(h, width - d);
        let (rear, lead1, forward) = stance(&body, width, setup, target.x < super::RECEIVE_X);
        // Straddle the infield corner on the dirt. Local axes follow the
        // two edges of the rotated bag and mirror with the throwing hand.
        let toe = (y - Vec3::X).normalized();
        let across = (-Vec3::X - y).normalized();
        let dirt = across * (HALF_BAG + 0.5 * SHOE_WIDTH + 0.08) + toe * 0.11;
        let lead0 = toe * (HALF_BAG + 0.5 * body.sole_length() + 0.015);
        // In the mirrored stance the throwing shoulder faces the runner.
        // Set the pivot farther into fair territory while waiting on the dirt.
        let rear0 = if setup == Setup::OnBag {
            rear
        } else if y.y > 0.0 && route != Route::OriginalDrill {
            dirt - ACROSS * (0.05 * h)
        } else {
            dirt
        };
        let ready = y * (0.16 * h) + Vec3::new(-0.60, 0.0, 0.64 * h);
        let initial = Plant {
            pose: body.receive(rear0, lead0, 0.0, ready)?,
            lean: 0.0,
            forward: 0.0,
        };
        let plant = |a, b, lean, forward| -> Option<Plant> {
            Some(Plant {
                pose: body.reach(a, b, lean, forward, target)?,
                forward,
                lean,
            })
        };
        let lean = 30.0 * DEG * reach(0.0);
        let anchored = plant(rear, lead1, lean, forward)?;
        // Test the anchored reach before committing. On an overthrow,
        // save the full lean for the receive and keep room to gather the
        // rear shoe alongside the lead shoe without crossing them [E].
        let short = (target - anchored.pose.pocket).dot(y);
        let d = (short + 0.12).clamp(0.40 * h, 0.56 * h);
        let step_off = match route {
            Route::Hold => false,
            Route::Shuffle => true,
            Route::OriginalDrill => short > POCKET,
        };
        let first = if step_off {
            let side_step = (0.65 * h).max(rear.dot(y) + d + 0.11 * h);
            let shoe = y * side_step + Vec3::X * lead1.x;
            plant(rear, shoe, lean * 0.5, 0.0)?
        } else {
            anchored
        };
        let mut steps = vec![Stride::new(
            &body,
            player,
            player.reaction,
            initial,
            first,
            false,
        )?];
        if step_off {
            let shoe = first.pose.receiving.sole;
            let shifted = Vec3::X * shoe.x + y * (rear.dot(y) + d);
            let gathered = plant(shifted, shoe, lean, 0.0)?;
            steps.push(Stride::new(
                &body,
                player,
                steps[0].end(),
                first,
                gathered,
                false,
            )?);
            // If the read is already in reach with weight on both feet,
            // stop here. Otherwise open the stance once more.
            if (target - gathered.pose.pocket).norm() > POCKET || gathered.pose.lead_load() >= 1.0 {
                let side = d + h * (0.18 + 0.54 * reach(d));
                let lead = y * side + Vec3::X * (target.x - h * 0.15 * (1.0 - reach(d)));
                let last = plant(shifted, lead, 30.0 * DEG * reach(d), 0.0)?;
                steps.push(Stride::new(
                    &body,
                    player,
                    steps[1].end(),
                    gathered,
                    last,
                    false,
                )?);
            }
        }
        let mut motion = Self {
            body,
            steps,
            response: None,
            read: Read::Drill,
            line: None,
            glove_contact: None,
            swipe: None,
        };
        motion.time_receive(arrival, target, player)?;
        Some(motion)
    }

    /// Read early, commit late. Keep the glove moving through the expected
    /// arrival, leaving a little follow-through at the end of the reach [E].
    /// A rushed receiver still has to cover the entire path at his own pace.
    fn time_receive(&mut self, arrival: f64, target: Vec3, player: &FielderAttrs) -> Option<()> {
        let last = self.steps.last()?;
        let spare = arrival - (last.start + RECEIVE_PROGRESS * last.duration);
        if spare <= 0.0 {
            return Some(());
        }

        // Use time before the first step to sink into the stance and
        // present the glove with both feet available to push off. Include
        // the new starting posture when budgeting the first stride.
        let first = self.steps[0];
        let mut start = player.reaction + spare;
        if spare >= MIN_STEP_S {
            let body = &self.body;
            let stance = first.from.pose;
            let direction = (target - stance.pocket).normalized();
            let loaded = Plant {
                pose: body.receive_at(
                    stance.throwing.sole,
                    stance.receiving.sole,
                    0.0,
                    0.0,
                    stance.pocket + direction * (0.07 * body.height()),
                    first.from.hips() - Vec3::Z * (0.035 * body.height()),
                )?,
                lean: 0.0,
                forward: 0.0,
            };
            let mut track = Stride::new(body, player, player.reaction, first.from, loaded, false)?;
            let stride = Stride::new(body, player, start, loaded, first.to, false)?;
            let fraction = if self.steps.len() == 1 {
                RECEIVE_PROGRESS
            } else {
                1.0
            };
            let available = spare + fraction * (first.duration - stride.duration);
            if available >= track.duration {
                track.duration = available;
                self.steps[0] = stride;
                self.steps.insert(0, track);
                start = player.reaction;
            }
        }
        for step in &mut self.steps {
            step.start = start;
            start = step.end();
        }
        Some(())
    }

    /// Finish the current plant, brake, then push in the other direction.
    /// A ball caught during a step cannot reverse that step in midair.
    pub(super) fn finish(
        &mut self,
        crossing: f64,
        control: Option<f64>,
        player: &FielderAttrs,
    ) -> Option<()> {
        // Let a committed stride finish even on a miss. Do not begin a
        // fresh step toward an intercept that has already passed.
        let until = control.unwrap_or(crossing);
        if self.steps[0].start >= until {
            // An early deflection or a bad read can end the attempt
            // before the first move. Keep the ready pose for inspection.
            let ready = self.steps[0].from;
            self.steps = vec![Stride::new(
                &self.body,
                player,
                player.reaction,
                ready,
                ready,
                false,
            )?];
            return Some(());
        }
        self.steps.retain(|s| s.start < until);
        let Some(control) = control else {
            return Some(());
        };
        let mut start = self.end().max(control) + RELOAD_S;
        for i in (0..self.steps.len()).rev() {
            if self.steps[i].foot == Foot::Neither {
                continue;
            }
            let step = self.steps[i];
            let into_field =
                self.body.lateral().y < 0. && step.foot == Foot::Lead && self.on_bag(&step.to.pose);
            if step.tap.is_some() || into_field {
                let inside = ACROSS * (-0.32 * self.body.height());
                let lead = if into_field {
                    ALONG * (-0.36 * self.body.height()) + inside
                } else {
                    step.from.pose.receiving.sole
                };
                let aim = if into_field {
                    step.from.pose.pocket + inside * 0.6
                } else {
                    step.from.pose.pocket
                };
                // Recover with the pivot still on first. Reversing the
                // entire exchange would unnecessarily step off the bag.
                let set = Plant {
                    pose: self
                        .body
                        .receive(step.to.pose.throwing.sole, lead, 0.0, aim)?,
                    lean: 0.0,
                    forward: 0.0,
                };
                let recover = Stride::new(&self.body, player, start, step.to, set, true)?;
                self.steps.push(recover);
                break;
            }
            let back = step.back(start);
            start = back.end();
            self.steps.push(back);
        }
        Some(())
    }

    /// A collision can interrupt even a committed stride. Keep every
    /// earlier sample. Regain the pivot, then step out of the running lane.
    pub fn check(&mut self, response: Response, player: &FielderAttrs) -> Option<()> {
        let at = response.at;
        let step = *self.current(at);
        self.response = Some(response);
        if self.line.is_some() {
            if self.swipe.is_some_and(|start| at < start) {
                self.swipe = None;
                self.steps.truncate(1);
            }
            return Some(());
        }
        if step.returning {
            return Some(());
        }
        let u = step.progress(at);
        let w = ease(u);
        let mut from = Plant {
            pose: step.pose(&self.body, u)?,
            lean: step.from.lean + (step.to.lean - step.from.lean) * w,
            forward: step.from.forward + (step.to.forward - step.from.forward) * w,
        };
        let support = step.support(u);
        let anchor = self
            .steps
            .iter()
            .filter(|s| s.start <= at)
            .find(|s| self.on_bag(&s.to.pose))
            .map(|s| s.to.pose.throwing.sole)
            .unwrap_or_else(|| {
                if self.on_bag(&from.pose) {
                    from.pose.throwing.sole
                } else {
                    stance(&self.body, 0., Setup::Straddle, false).0
                }
            });
        self.steps.retain(|s| s.start <= at);
        let mut start = at;
        let h = self.body.height();
        let inside = ACROSS * (-0.32 * h);
        let ready = ALONG * (-0.36 * h) + inside;
        let hand = ready + Vec3::Z * (0.64 * h);
        let mut plant = |a, b| {
            let to = Plant {
                pose: self.body.receive(a, b, 0., hand)?,
                lean: 0.,
                forward: 0.,
            };
            let stride = Stride::new(&self.body, player, start, from, to, true)?;
            start = stride.end();
            self.steps.push(stride);
            from = to;
            Some(())
        };
        let [a, b] = step.soles(u);
        if a != anchor {
            // With the pivot off first, gather the lead leg if the feet
            // are too far across for one step back.
            let gather = !support.lead_planted
                || (support.rear_planted && ground_distance(b - anchor) > 0.72 * h);
            let lead = if gather {
                let c = a - ALONG * (0.25 * h);
                plant(a, c)?;
                c
            } else {
                b
            };
            plant(anchor, lead)?;
        }
        plant(anchor, ready)?;
        Some(())
    }

    fn clock(&self, t: f64) -> f64 {
        self.response.map_or(t, |r| r.clock(t))
    }

    fn time(&self, step: f64) -> f64 {
        self.response.map_or(step, |r| r.time(step))
    }

    pub(super) fn end(&self) -> f64 {
        self.time(self.steps.last().expect("initial reach").end())
    }

    fn current(&self, t: f64) -> &Stride {
        self.steps
            .iter()
            .rev()
            .find(|s| t >= s.start)
            .unwrap_or(&self.steps[0])
    }

    pub(super) fn soles(&self, t: f64) -> [Vec3; 2] {
        let t = self.clock(t);
        let step = self.current(t);
        step.soles(step.progress(t))
    }

    pub(super) fn pose(&self, t: f64) -> Option<Pose> {
        let step_time = self.clock(t);
        let step = self.current(step_time);
        let p = step.pose(&self.body, step.progress(step_time))?;
        let mut pose = self.response.map_or(p, |r| r.apply(t, p));
        if let Some(touch) = &self.glove_contact {
            touch.follow(&self.body, t, &mut pose)?;
        }
        Some(pose)
    }

    pub(super) fn support(&self, now: f64) -> Support {
        let t = self.clock(now);
        let step = self.current(t);
        let mut status = step.support(step.progress(t));
        if t < step.start {
            status.phase = "Ready";
        }
        if t >= step.end() {
            status.phase = "Set";
        }
        if let Some(start) = self.line
            && t >= start
            && t < self.steps[0].end()
        {
            status.phase = "Down the line";
        } else if self.swipe.is_some_and(|start| t >= start) && t < self.end() {
            status.phase = if self.steps.get(1).is_some_and(|s| t < s.end()) {
                "Swipe"
            } else {
                "Recovering"
            };
        }
        if let Some(r) = self.response
            && let Some(phase) = r.phase(now)
        {
            status.phase = phase;
            if status.rear_planted
                && status.lead_planted
                && let Some(step_pose) = step.pose(&self.body, step.progress(t))
            {
                let p = r.apply(now, step_pose);
                // A landing foot takes weight progressively even with a
                // shifted mass centre. Preserve zero load at touchdown.
                let w = status.lead_load;
                let shift = p.lead_load() - step_pose.lead_load();
                status.lead_load = (w + 4. * w * (1. - w) * shift).clamp(0., 1.);
            }
        }
        status
    }

    pub(super) fn events(&self) -> impl Iterator<Item = (f64, &'static str)> + '_ {
        self.steps.iter().enumerate().flat_map(|(i, s)| {
            let next = self
                .steps
                .get(i + 1)
                .map_or(f64::INFINITY, |n| self.time(n.start));
            let event = |u, label| (self.time(s.start + s.duration * u), label);
            let tap = s.tap.map(|(_, down)| {
                event(
                    down,
                    if s.charge {
                        "Rear foot plants"
                    } else {
                        "Pivot taps first"
                    },
                )
            });
            let lift =
                (s.foot == Foot::Lead && !s.returning).then(|| event(s.lift, "Lead foot lifts"));
            let plant = match s.foot {
                Foot::Rear => Some(event(s.land, "Rear foot plants")),
                Foot::Lead => Some(event(s.land, "Lead foot plants")),
                Foot::Neither => None,
            };
            [tap, lift, plant]
                .into_iter()
                .flatten()
                .filter(move |(t, _)| *t <= next)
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

    /// Only the pivot foot can touch first in this drill. A setup
    /// tap can complete a force if the ball was already secured.
    pub(super) fn bag_contacts(&self) -> (Option<f64>, Option<f64>, Option<f64>) {
        let (mut tap, mut leave, mut back) = (None, None, None);
        for (i, step) in self.steps.iter().enumerate() {
            let end = self
                .steps
                .get(i + 1)
                .map_or(step.end(), |n| n.start.min(step.end()));
            let on = step
                .soles(step.progress(end))
                .into_iter()
                .any(|p| bag_gap(p, self.body.sole_length(), self.body.lateral().y < 0.) == 0.);
            if self.on_bag(&step.from.pose) == on {
                continue;
            }
            if on {
                // The sole descends onto the bag at the end of its swing.
                if let Some((_, down)) = step.tap {
                    tap = Some(self.time(step.start + step.duration * down));
                } else {
                    back = Some(self.time(step.start + step.duration * step.land));
                }
            } else {
                leave = Some(first_true(self.time(step.start), self.time(end), |t| {
                    self.pose(t).is_some_and(|p| !self.on_bag(&p))
                }));
            }
        }
        (tap, leave, back)
    }
}

#[cfg(test)]
mod tests;
