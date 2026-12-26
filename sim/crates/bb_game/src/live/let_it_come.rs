//! An infielder with time in hand lets a ground ball come to him (agent-models §5.2, "Let it
//! come"). The first place where he can take it under control is not the best one: until the
//! runner makes it a race, a later take costs no out, and he has the ball in front of him longer.
//! MLB's middle infielders take balls of 95 mph and more about where they stood; ours came in
//! 3 to 4 m for them (docs/calibration/2026-12-26-infield-depth.md).

/// The deadlines, by base, that his first take under control meets: the outs he does not give up
/// by waiting. None before he has such a take, or once waiting longer would cost him one.
#[derive(Clone, Copy, Default)]
pub(super) struct Wait(Option<[bool; 5]>);

impl Wait {
    /// He has a take under control whose throw to base `b` would be ready at `ready(b)`.
    pub(super) fn from(deadline: &[Option<f64>; 5], ready: impl Fn(u8) -> f64) -> Self {
        #[cfg(test)]
        if NO_WAIT.with(|c| c.get()) {
            return Wait::default();
        }
        let mut meets = [false; 5];
        for (b, d) in deadline.iter().enumerate() {
            meets[b] = d.is_some_and(|d| ready(b as u8) <= d);
        }
        Wait(Some(meets))
    }

    pub(super) fn on(&self) -> bool {
        self.0.is_some()
    }

    /// Whether a later take, its throw to base `b` ready at `ready(b)`, still makes every out the
    /// first one did.
    pub(super) fn keeps(&self, deadline: &[Option<f64>; 5], ready: impl Fn(u8) -> f64) -> bool {
        self.0.is_some_and(|meets| {
            (0..5).all(|b| !meets[b] || deadline[b].is_some_and(|d| ready(b as u8) <= d))
        })
    }
}

#[cfg(test)]
thread_local! {
    /// Test switch: he takes the first ball he can take under control, as before 2026-12-26.
    pub(super) static NO_WAIT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_later_take_must_make_every_out_the_first_one_did() {
        // Second by 2.0 s, first by 3.0 s; the throw to second is the shorter by 0.3 s.
        let deadline = [None, Some(3.0), Some(2.0), None, None];
        let ready = |t: f64| move |b: u8| if b == 2 { t } else { t + 0.3 };
        let both = Wait::from(&deadline, ready(1.8));
        assert!(both.on() && both.keeps(&deadline, ready(1.95)));
        assert!(
            !both.keeps(&deadline, ready(2.1)),
            "the force at second is given up"
        );
        // Too late for second from the start: he has only the batter to keep.
        let batter = Wait::from(&deadline, ready(2.2));
        assert!(batter.keeps(&deadline, ready(2.6)) && !batter.keeps(&deadline, ready(2.8)));
        assert!(!Wait::default().on());
    }
}
