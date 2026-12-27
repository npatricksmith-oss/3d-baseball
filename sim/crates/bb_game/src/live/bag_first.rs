//! The first baseman's plan for a ground ball near his bag (agent-models §5.2, "First base
//! first"). An infielder comes to a ball for the throw he expects, with a runner on first the one
//! to second. Close to first there is another double play: touch the bag, then throw to second
//! for the tag. For that one he takes the ball where he can go straight to the bag with it, not
//! two or three metres in on the grass, moving away from it. On the same balls, MLB's first
//! basemen take it that much deeper and step on first themselves in about 60% of the plays
//! (docs/calibration/2026-12-26-on-his-way-to-first.md).
use super::*;

const B1: usize = 2;

/// A take and what it is worth to him, in outs weighted as the holder weights them (§5.6).
#[derive(Clone, Copy)]
pub(super) struct BagTake {
    pub at: Vec3,
    pub t_ball: f64,
    pub arrive: f64,
    pub value: f64,
}

/// The chance the ball is there first, as a fielder judges a race; nothing below the chance he
/// would act on.
fn race(runner_at: f64, ball_at: f64) -> f64 {
    phi((runner_at - ball_at) / RACE_SIGMA_S)
}

impl Sim<'_> {
    /// Whether first base first is a double play for man `i`: the first baseman, with a runner
    /// forced from first only and fewer than two out.
    pub(super) fn plans_for_his_bag(&self, i: usize) -> bool {
        i == B1 && self.st.outs < 2 && self.throw_bases(i) == 1 << 2 && self.force_pending_at(1)
    }

    /// Whether a ball that goes by him at `p`, moving `bv`, does so on his way to the bag: to that
    /// side of him, too wide to take in front of his body, and no deeper than the bag.
    pub(super) fn beside_his_bag(&self, st: &Fielder, p: Vec3, bv: Vec3) -> bool {
        let bag = base_pos(1);
        let way = Vec3::new(bv.x, bv.y, 0.0).normalized();
        let wide = |q: Vec3| {
            let d = q - st.pos;
            d - way * d.dot(way)
        };
        wide(p).norm() > BODY_R && wide(p).dot(wide(bag)) > 0.0 && (p - bag).dot(way) <= BAG_TOUCH_M
    }

    /// When a typical runner who started on `start` reaches the next base, from what everyone
    /// sees of him now. Until he has reacted to the hit he is not yet on his way.
    fn seen_eta(&self, start: u8) -> Option<f64> {
        self.r
            .iter()
            .find(|r| r.start == start && !r.out && !r.scored)
            .map(|r| {
                let off = self.t.max(self.inp.t_contact + RUNNER_CONTACT_REACT_S);
                off + runner_eta_to(r.s, start + 1, r.v)
            })
    }

    /// The worth of two outs in a row, the first with chance `p1` and weight `w1`: the holder's
    /// rule (§5.6), and the same total whichever of the two men is out first.
    fn two_outs(&self, i: usize, p1: f64, w1: f64, p2: f64) -> f64 {
        let both = out_weight_at(2, self.st.outs, true) + if self.st.outs == 0 { 0.9 } else { 1.0 };
        let more = if p2 > RACE_MIN_P {
            self.f[i].a.throw_choice.continuation_weight * p2 * p2 * (both - w1)
        } else {
            0.0
        };
        p1 * p1 * (w1 + more)
    }

    /// The worth to him of throwing to second first, the throw there at `ready` by his plan (the
    /// take, his plant and the flight): the force, then the pivot man's throw to first.
    pub(super) fn second_first_value(&self, i: usize, st: &Fielder, ready: f64) -> f64 {
        let (Some(runner), Some(batter)) = (self.seen_eta(1), self.seen_eta(0)) else {
            return 0.0;
        };
        let avg = FielderAttrs::average(3);
        let at_second = ready + st.a.transfer + 0.05;
        let at_first = at_second
            + throwing::pivot_s(avg.transfer_quick, false)
            + throw_time(THROW_EFFORT * avg.arm * throwing::PIVOT_SHARE, BASE_L);
        self.two_outs(
            i,
            race(runner, at_second),
            out_weight_at(2, self.st.outs, true),
            race(batter, at_first),
        )
    }

    /// Taking the ball at `p` at time `t`, arriving there at `vel`: when he touches first with
    /// it, by the movement he will make (`holder::carry_step`), and the worth of that and the
    /// tag at second after it.
    pub(super) fn bag_first_value(
        &self,
        i: usize,
        st: &Fielder,
        p: Vec3,
        t: f64,
        vel: Vec3,
    ) -> f64 {
        let (Some(runner), Some(batter)) = (self.seen_eta(1), self.seen_eta(0)) else {
            return 0.0;
        };
        let bag = base_pos(1);
        let (mut pos, mut v, mut at) = (p, vel, t);
        while m::hypot(bag.x - pos.x, bag.y - pos.y) > BAG_TOUCH_M {
            if at >= batter {
                return 0.0;
            }
            (pos, v) = holder::carry_step(pos, v, bag, &st.a, self.plant_mps2(), false);
            at += DT;
        }
        let to = base_pos(2) - bag;
        // He faces the ball as he takes it. A race for two outs: he hurries the exchange, as the
        // holder does (`carried_release`), and owes the step and turn off the bag.
        let turn = throwing::turn_extra_s(Vec3::ZERO - p, to, st.a.throws);
        let quickest = SetUp::routine(st.a.transfer, st.a.transfer_quick, turn, 0.0).earliest_s;
        let release = (at + carry_touch_extra_s(v, None, to, st.a.throws)).max(t + quickest);
        let arm = THROW_EFFORT * st.a.arm * infield_share(i, bag, 2);
        let tag = FielderAttrs::average(5).tag_apply_s + crate::play::tag_extra_at(2);
        let tagged = release + throw_time(arm, to.norm()) + 0.05 + tag;
        self.two_outs(
            i,
            race(batter, at),
            out_weight_at(1, self.st.outs, true),
            race(runner, tagged),
        )
    }
}
