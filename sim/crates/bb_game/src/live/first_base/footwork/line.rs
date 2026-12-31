//! Read a throw heading across the batter-runner's lane and get to it on
//! the infield side. Both the decision and the target use the perceived flight.
use super::super::{Approach, CLOSE_S, Contact, Glove, Trajectory, Trial, ball_body, impact};
use super::*;

/// The receiver's assessment at reaction time. Never inferred from a call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Read {
    SafeReach,
    BeyondReach,
    RunnerInWay,
    LatePlant,
    Drill,
}

impl Motion {
    pub(in super::super) fn choose(
        body: Skeleton,
        trial: &Trial,
        predicted: &Trajectory,
        arrival: f64,
        runner: &Approach,
    ) -> Option<(Self, f64)> {
        let (target, incoming) = predicted.at(arrival);
        let player = &trial.player;
        if !trial.protect_lane {
            return Some((
                Self::new(body, target, arrival, player, trial.setup)?,
                arrival,
            ));
        }

        // First try to hold the bag. Test the moving reach on the flight
        // he saw. Presentation error and the real flight affect execution.
        let mut hold = Self::plan(body, target, arrival, player, trial.setup, Route::Hold)?;
        let glove = Glove::new(body, player.reaction, incoming, 0.)?;
        let (at, _, contact) = glove.crossing(&hold, predicted)?;
        let through = at + CLOSE_S;
        let on = hold.on_bag(&hold.pose(at)?) && hold.on_bag(&hold.pose(through)?);
        // Include the time needed to brake and get clear after securing
        // the ball. A runner who is still up the line can reach an
        // outstretched arm before the receiver can pull it back.
        let mut projected = hold.clone();
        projected.finish(at, Some(through), player)?;
        let traffic = projected.crowded(
            runner,
            player.reaction,
            projected.end().min(runner.scheduled),
        )? || ball_body::intersect(runner, predicted, at).is_some();
        let read = if traffic {
            Read::RunnerInWay
        } else if !on {
            Read::LatePlant
        } else if contact != Contact::Pocket {
            Read::BeyondReach
        } else {
            Read::SafeReach
        };
        hold.read = read;
        if read == Read::SafeReach || read == Read::LatePlant {
            // A late pivot is already off first. Secure the throw on the
            // way to the base and let the actual touch determine the race.
            return Some((hold, arrival));
        }

        // When the throw crosses the lane, first try to cut it off on
        // the infield side. Otherwise release the pivot and chase it.
        if body.lateral().y < 0.
            && let Some(at) = hold.intercept(trial, predicted, arrival)
        {
            return Some((hold, at));
        }
        let mut free = Self::plan(body, target, arrival, player, trial.setup, Route::Shuffle)?;
        free.read = read;
        Some((free, arrival))
    }

    // The lane must also be clear through braking, while there is still a runner approaching.
    fn crowded(&self, runner: &Approach, read: f64, through: f64) -> Option<bool> {
        // Project the runner from his approach. Include arms, legs,
        // shoes and the space the mitt will occupy during closure.
        let reach = self
            .steps
            .iter()
            .find(|step| !step.returning && step.foot != Foot::Neither)
            .map_or(read, |step| step.start);
        let mut t = read.max(runner.scheduled - 5. / runner.speed);
        while t <= through {
            let gap = impact::separation(self, runner, t)?
                .min(ball_body::glove_gap(runner, t, self.pose(t)?.pocket)?.0);
            // Leave one centimetre of margin during the reach [E].
            let clearance = if t < reach { 1e-7 } else { 0.01 };
            if gap < clearance {
                return Some(true);
            }
            if t >= through {
                break;
            }
            t = (t + (gap / 60.).clamp(1e-5, 0.02)).min(through);
        }
        Some(false)
    }

    fn intercept(&mut self, trial: &Trial, predicted: &Trajectory, arrival: f64) -> Option<f64> {
        let h = self.body.height();

        // The intercept station is where the read crosses the inside
        // of the baseline. The player can be late or misjudge this point.
        let at = first_true(trial.player.reaction, arrival, |t| {
            predicted.at(t).0.dot(ACROSS) >= -0.04 * h
        });
        let target = predicted.at(at).0;
        let initial = self.steps[0].from;
        // Shorten the crossover when the throw is beyond the whole
        // step. Aim for the ball even when the arm will come up short.
        let space = (-target.dot(ALONG)).clamp(1.05 * h, 1.41 * h);
        // One push across the infield dirt followed by a longer
        // glove-side stride. Both plants stay inside the runner's lane.
        let rear = -ALONG * (space - 0.91 * h) - ACROSS * (0.24 * h);
        let lead = -ALONG * (space - 0.27 * h) - ACROSS * (0.12 * h);
        let lean = 30. * DEG * (-target.y / (0.90 * h)).clamp(0., 1.);
        let forward = 25. * DEG;
        let finish = Plant {
            pose: self.body.reach(rear, lead, lean, forward, target)?,
            lean,
            forward,
        };
        let mut step = Stride::new(
            &self.body,
            &trial.player,
            trial.player.reaction,
            initial,
            finish,
            false,
        )?;
        step.start = step.start.max(
            (at - 0.96 * step.duration)
                .min(trial.runner_distance / trial.runner_speed - step.duration),
        );
        self.steps = vec![step];
        self.line = Some(step.start);
        Some(at)
    }
}

impl Motion {
    pub(in super::super) fn swipe_back(
        &mut self,
        control: Option<f64>,
        player: &FielderAttrs,
        runner: &Approach,
    ) -> Option<()> {
        let from = self.steps[0].to;
        let (a, b) = (from.pose.throwing.sole, from.pose.receiving.sole);
        let h = self.body.height();
        let level = from.hips();
        let start = self.end().max(control.unwrap_or_default());
        let (mut plant, mut next) = (from, start);
        if control.is_some() && start < runner.scheduled {
            let aim = ALONG * (level.dot(ALONG) + 0.15 * h)
                + ACROSS * (0.24 * h)
                + Vec3::Z * (runner.body.height() * 0.63);
            let lean = 23. * DEG;
            let forward = 5. * DEG;
            let pose = self.body.reach(a, b, lean, forward, aim)?;
            let to = Plant {
                pose,
                lean,
                forward,
            };
            let mut swipe = Stride::new(&self.body, player, start, from, to, true)?;
            // Time full extension for the runner passing the mitt. A close
            // runner can go by before the arm can get there. Farther away,
            // keep the ball secured until he's approaching the tag point.
            let pass = runner.scheduled + pose.pocket.dot(ALONG) / runner.speed;
            swipe.start = start.max(pass - swipe.duration);
            self.swipe = Some(swipe.start);
            plant = to;
            next = swipe.end();
            self.steps.push(swipe);
        }
        let pose = self
            .body
            .receive(a, b, 0., level + Vec3::new(-0.25, -0.15, 0.35))?;
        let to = Plant {
            pose,
            lean: 0.,
            forward: 0.,
        };
        self.steps
            .push(Stride::new(&self.body, player, next, plant, to, true)?);
        Some(())
    }
}
