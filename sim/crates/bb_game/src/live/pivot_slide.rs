//! A close force retires the runner immediately. His momentum still occupies
//! the lane during this possession, even in games with recording turned off.
use super::*;

#[derive(Clone, Copy, Debug)]
pub struct PivotSlide {
    pub runner: AgentId,
    pub fielder: AgentId,
    /// Force touch and the later, purely physical arrival of the heel.
    pub at: f64,
    pub end: f64,
    pub from: Vec3,
    pub clear_to: Vec3,
}

impl Sim<'_> {
    pub(super) fn note_pivot_slide(&mut self, k: usize, at: f64, from: Vec3) {
        let Ball::Held { by } = self.ball else { return };
        let f = &self.f[by];
        let r = &self.r[k];
        let bag = base_pos(2);
        let distance = (bag - from).norm();
        let speed = r.direction * r.v;
        // A tag can also be scored as a force. Only the bag touch starts
        // this pivot. The umpire's later signal plays no part in it.
        // A runner already off his feet (agent-models §6.2, "Coming into a base") has lost
        // some of the speed the gate asks for. He still carries through the force.
        let off_his_feet = r.slide.is_some_and(|s| s.base == 2) && distance >= 0.04 && speed > 1.0;
        if r.start != 1
            || !(off_his_feet || throwing::sliding_into_second(distance, speed))
            || !matches!(self.out.facts.last(), Some(Input::BaseTouched {
                agent, base: 2, holding_ball: true, ..
            }) if *agent == f.id)
        {
            return;
        }
        // Step to the side already favoured by his momentum. Let the usual
        // acceleration and braking laws move him from the actual touch.
        let normal = Vec3::new(1.0, 1.0, 0.0).normalized();
        let side = if (stop_point(f) - bag).dot(normal) > 0.0 {
            1.0
        } else {
            -1.0
        };
        self.out.pivot_slide = Some(PivotSlide {
            runner: r.id,
            fielder: f.id,
            at,
            // Constant deceleration to half the entry speed [E].
            end: at + distance / (0.75 * speed),
            from,
            clear_to: bag + normal * (side * 0.85),
        });
    }

    pub(super) fn current_slide(&self, by: usize) -> Option<PivotSlide> {
        self.out
            .pivot_slide
            .filter(|s| self.f[by].id == s.fielder && self.secured_at <= s.at)
    }

    pub(super) fn slide_delay(&self, by: usize, target: Vec3) -> f64 {
        if (target - base_pos(1)).norm() < 5.0 && self.current_slide(by).is_some() {
            throwing::PIVOT_SLIDE_DELAY_S
        } else {
            0.0
        }
    }
}
