//! What the man who fields a ground ball does about the runner forced to second: every chance,
//! with a throw there or not (docs/second-base.md). Read only.
//!
//! The choice trace writes a row when he sets off with the ball, when he settles a two-out
//! choice and when he lets the ball go. It writes nothing while he only holds it. So a chance
//! with no row is `NoRecord`, never "not considered".
use bb_game::live::{choice_trace, job_trace};
use bb_game::play::base_pos;
use bb_math::Vec3;

/// The live play's own numbers, repeated to read its table (`live.rs`; they are private): the
/// chance of an out below which he does not try, the time in hand a pitcher wants at second, the
/// values that count as equal, how
/// near the bag a man can take a throw, and how near it he touches it.
const RACE_MIN_P: f64 = 0.3;
const P_FORCE_SECOND_SURE_S: f64 = 0.7;
const NEAR_TIE_VALUE: f64 = 0.02;
pub const RECEIVE_REACH_M: f64 = 1.5;
pub const BAG_TOUCH_M: f64 = 0.6;
/// What the table adds to a throw's arrival before it calls the out made, s.
pub const OUT_MARGIN_S: f64 = 0.05;
const DT: f64 = 1.0 / 60.0;
/// A man moves toward the bag from this speed, m/s (this report's own line).
const MOVING_MPS: f64 = 0.5;

/// What he did with the ball.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Act {
    ThrowSecond,
    /// He made the force himself.
    CarrySecond,
    /// He ran there himself and the runner was first.
    CarrySecondLate,
    /// He tagged the runner from first.
    TagRunner,
    ThrowFirst,
    CarryFirst,
    /// A throw to second when the runner was there already, or was out.
    ThrowSecondAfter,
    /// A throw or a run to third or home.
    OtherBase,
    /// He put another man out himself, and threw nowhere.
    OtherOut,
    /// He kept the ball and ran to no base.
    Held,
    /// The runner was not forced any more when he got the ball.
    ForceGone,
}

/// Why the play at second lost in his own table.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Why {
    /// He gave it no more than a 30% chance: under the gate, not a play.
    NoChance,
    /// A play, but another was worth more.
    WorthLess,
    /// As good as another play, which had more time in hand or needed no throw.
    NearTie,
    /// Worth the most, but with two out he takes the routine throw to first.
    TwoOutRoutine,
    /// Worth the most, but a pitcher wants 0.7 s in hand there.
    PitcherCaution,
    /// Worth the most in this table. The table does not say why he left it.
    Unexplained,
}

/// Whether he weighed the force at second when he committed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum View {
    Chose,
    Rejected(Why),
    /// The runner was at second already, or was out, when he committed.
    ForceOver,
    /// His table at the commitment has no play on this runner at second.
    NotWeighed,
    /// No row for this possession. It is unknown what he weighed.
    NoRecord,
}

/// One possession of the first man to field the ball, as facts and traces give it.
pub struct Hold<'a> {
    pub holder: u16,
    /// The runner from first.
    pub runner: u16,
    pub gather: f64,
    pub forced: bool,
    /// Before he let the ball go: he made the force at second, tagged the runner from first, or
    /// put the batter out at first.
    pub own_second: bool,
    pub tagged: Option<f64>,
    pub own_first: bool,
    /// He put out another man.
    pub other_out: bool,
    /// When the runner from first got to second or was out.
    pub force_over: Option<f64>,
    /// When he let it go, and the base it was for.
    pub sent: Option<(f64, u8)>,
    /// A runner started on second.
    pub second_taken: bool,
    pub choices: &'a [choice_trace::Choice],
}

pub struct Decision<'a> {
    pub act: Act,
    /// He set off for second with the ball and then gave that up.
    pub gave_up: bool,
    pub view: View,
    /// His table at the commitment, and in it his play at second and the one he took.
    pub at: Option<&'a choice_trace::Choice>,
    pub second: Option<&'a choice_trace::OptionEstimate>,
    pub taken: Option<&'a choice_trace::OptionEstimate>,
}

fn sure(p: Option<f64>) -> f64 {
    p.unwrap_or(0.0)
}

pub fn decide<'a>(h: &Hold<'a>) -> Decision<'a> {
    // A tag ends the choice about this runner, whatever he threw later.
    let sent = h.sent.map_or(f64::INFINITY, |s| s.0);
    let end = h.tagged.filter(|_| !h.own_second).unwrap_or(sent);
    let over = |t: f64| h.force_over.is_some_and(|x| x <= t - DT / 2.0);
    let rows: Vec<&choice_trace::Choice> = h
        .choices
        .iter()
        .filter(|c| c.holder == h.holder && (c.possession - h.gather).abs() < DT / 2.0)
        .filter(|c| c.t <= end + DT / 2.0)
        .collect();
    let carried = |b: u8| {
        rows.iter()
            .rev()
            .find(|c| c.action == "carry" && c.base == b)
    };
    let last_carry = rows.iter().rev().find(|c| c.action == "carry");
    let act = if !h.forced {
        Act::ForceGone
    } else if h.own_second {
        Act::CarrySecond
    } else if h.tagged.is_some() {
        Act::TagRunner
    } else if h.own_first {
        Act::CarryFirst
    } else {
        match (h.sent, last_carry.map(|c| c.base)) {
            (Some((t, 2)), _) if over(t) => Act::ThrowSecondAfter,
            (Some((_, 2)), _) => Act::ThrowSecond,
            (Some((_, 1)), _) => Act::ThrowFirst,
            (Some(_), _) => Act::OtherBase,
            (None, Some(2)) => Act::CarrySecondLate,
            (None, Some(1)) => Act::CarryFirst,
            (None, Some(_)) => Act::OtherBase,
            (None, None) if h.other_out => Act::OtherOut,
            (None, None) => Act::Held,
        }
    };
    let ran = matches!(act, Act::CarrySecond | Act::CarrySecondLate);
    let chose = ran || act == Act::ThrowSecond;
    // The row of the commitment: the moment a two-out choice was settled, the run he made, or
    // the throw.
    let at = match act {
        Act::CarrySecond | Act::CarrySecondLate => rows
            .iter()
            .find(|c| c.action == "carry" && c.base == 2)
            .copied(),
        Act::CarryFirst => carried(1).copied(),
        _ => rows
            .iter()
            .find(|c| c.action == "decide" && Some(c.base) == h.sent.map(|s| s.1))
            .or(rows.last())
            .copied(),
    };
    let here = |o: &&choice_trace::OptionEstimate| o.runner == h.runner && o.base == 2 && o.force;
    let taken = at.and_then(|c| c.options.get(c.selected_option?));
    let second = taken.filter(here).or_else(|| {
        let all = at?.options.iter().filter(here);
        all.max_by(|a, b| sure(a.value).total_cmp(&sure(b.value)))
    });
    let view = match (at, second) {
        _ if chose => View::Chose,
        (None, _) => View::NoRecord,
        (Some(c), None) if over(c.t) => View::ForceOver,
        (Some(_), None) => View::NotWeighed,
        (Some(c), Some(o)) => View::Rejected(why(h, c, o, taken)),
    };
    Decision {
        act,
        gave_up: !ran && carried(2).is_some(),
        view,
        at,
        second,
        taken,
    }
}

fn why(
    h: &Hold<'_>,
    c: &choice_trace::Choice,
    o: &choice_trace::OptionEstimate,
    taken: Option<&choice_trace::OptionEstimate>,
) -> Why {
    if sure(o.p_out) <= RACE_MIN_P {
        return Why::NoChance;
    }
    // Would it have won by value alone (`holder::pick`)? In a near tie a run comes first, then
    // the play with more time in hand.
    if let Some(x) = taken {
        let more = sure(o.value) - sure(x.value);
        let hand = |o: &choice_trace::OptionEstimate| (o.kind == "carry", o.runner_at - o.ball_at);
        if more < -NEAR_TIE_VALUE {
            return Why::WorthLess;
        }
        if more <= NEAR_TIE_VALUE && hand(x) >= hand(o) {
            return Why::NearTie;
        }
    }
    let hand = o.runner_at - o.ball_at;
    if c.outs == 2 && c.base == 1 {
        Why::TwoOutRoutine
    } else if h.holder & 0x7f == 1
        && c.outs < 2
        && !h.second_taken
        && o.kind == "throw"
        && hand < P_FORCE_SECOND_SURE_S
    {
        Why::PitcherCaution
    } else {
        Why::Unexplained
    }
}

/// How long a throw would wait for the man who takes it, s: 0 when he can take it before the ball
/// gets there. (He may still touch the bag a little after the catch: he times his run to cross it
/// with the throw.)
pub fn wait_for_cover(o: &choice_trace::OptionEstimate) -> Option<f64> {
    let ball = if o.through { o.via_at? } else { o.direct_at? };
    Some((o.receiver_at? - ball).max(0.0))
}

/// Whether middle infielder `i` was farther from second than his partner on the trace's first
/// tick (about 0.25 s after contact, when the jobs are given).
pub fn farther_man(ticks: &[job_trace::Tick], i: usize) -> Option<bool> {
    let partner = match i {
        3 => 5,
        5 => 3,
        _ => return None,
    };
    let bag = base_pos(2);
    let from = |p: Vec3| (p.x - bag.x).hypot(p.y - bag.y);
    let first = ticks.first()?;
    Some(from(first.pos[i]) > from(first.pos[partner]))
}

/// How the man who covers second got there, from his places every tick.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Cover {
    /// From the middle of the bag when the trace starts, m.
    pub from_m: f64,
    /// When he had the job, first moved toward the bag, could take a throw and could touch it.
    pub job_at: Option<f64>,
    pub moved_at: Option<f64>,
    pub reach_at: Option<f64>,
    pub touch_at: Option<f64>,
    /// He went for the ball first.
    pub chased: bool,
    /// How far he ran until he could take a throw, over the straight way; and his best speed.
    pub route: Option<f64>,
    pub best_mps: f64,
}

/// `until`: when the runner got to second or was out. What he does later is not his run to cover.
/// The trace starts when the jobs are given, so `job_at` and `moved_at` cannot be before that.
pub fn cover(ticks: &[job_trace::Tick], i: usize, until: f64) -> Option<Cover> {
    let bag = base_pos(2);
    let gap = |p: Vec3| (p.x - bag.x).hypot(p.y - bag.y);
    let first = ticks.first()?;
    let mut c = Cover {
        from_m: gap(first.pos[i]),
        ..Cover::default()
    };
    let mut ran = 0.0;
    let mut was = first.pos[i];
    for x in ticks.iter().take_while(|x| x.t <= until) {
        let (p, v) = (x.pos[i], x.vel[i]);
        let d = gap(p);
        ran += (p.x - was.x).hypot(p.y - was.y);
        was = p;
        if x.job[i] == 12 {
            c.job_at = c.job_at.or(Some(x.t));
        } else if x.job[i] == 1 && c.job_at.is_none() {
            c.chased = true;
        }
        let toward = (v.x * (bag.x - p.x) + v.y * (bag.y - p.y)) / d.max(1e-9);
        if d > BAG_TOUCH_M && toward >= MOVING_MPS {
            c.moved_at = c.moved_at.or(Some(x.t));
        }
        c.best_mps = c.best_mps.max(v.x.hypot(v.y));
        if d <= RECEIVE_REACH_M && c.reach_at.is_none() {
            c.reach_at = Some(x.t);
            let straight = c.from_m - RECEIVE_REACH_M;
            c.route = (straight > 1.0).then(|| ran / straight);
        }
        if d <= BAG_TOUCH_M {
            c.touch_at = c.touch_at.or(Some(x.t));
        }
    }
    Some(c)
}
