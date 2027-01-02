//! What the man who fields a ground ball does about the runner forced to second: every chance,
//! with a throw there or not (docs/second-base.md). Read only.
//!
//! The choice trace writes a row when he sets off with the ball, when he settles a two-out
//! choice and when he lets the ball go. It writes nothing while he only holds it. So a chance
//! with no row is `NoRecord`, never "not considered".
use bb_agents::throwing::ChoiceParams;
use bb_game::live::{choice_trace, job_trace};
use bb_game::play::base_pos;
use bb_math::Vec3;
use bb_rules::{Input, PlayState, RulesState};

/// The live play's own numbers, repeated to read its table (`live.rs` and `live/holder.rs`; they
/// are private): the chance of an out below which he does not try, the time in hand a pitcher
/// wants at second, the time in hand that makes an out routine, the values that count as equal and
/// the gain that makes him give up a run to a bag (both as a share of the best play's weight), how
/// near the bag a man can take a throw, and how near it he touches it.
const RACE_MIN_P: f64 = 0.3;
const P_FORCE_SECOND_SURE_S: f64 = 0.7;
const SAFE_MARGIN_S: f64 = 0.25;
const NEAR_TIE_VALUE: f64 = 0.02;
const KEEP_CARRY_VALUE: f64 = 0.1;
/// Up to this far he can toss the ball softly to a bag, m: to second, and a first baseman to
/// first (with the lead he gives a pitcher on the run); or to another bag. The two-out choice
/// takes off what the soft toss costs, and the trace does not hold that.
const LONG_TOSS_M: f64 = 21.0;
const TOSS_M: f64 = 12.0;
pub const RECEIVE_REACH_M: f64 = 1.5;
pub const BAG_TOUCH_M: f64 = 0.6;
/// What the table adds to a throw's arrival before it calls the out made, s.
pub const OUT_MARGIN_S: f64 = 0.05;
pub const DT: f64 = 1.0 / 60.0;
/// A man moves toward the bag from this speed, m/s (this report's own line).
const MOVING_MPS: f64 = 0.5;

/// A ball in hand before 1.1 s after contact. The game moves in ticks, and 66 of them make 1.1 s.
/// The times are sums of ticks, so their difference can be a hair under 1.1. Hence the count.
pub fn quick_gather(after_contact: f64) -> bool {
    (after_contact / DT).round() < 66.0
}

/// The force on the runner from first after one fact, by the rules.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Force {
    pub t: f64,
    pub on: bool,
    /// The fact is a runner's touch of a base. The live play moves the runners last on a tick,
    /// after the man with the ball has tagged, touched a bag, chosen and let the ball go.
    pub runner_moved: bool,
}

/// The runner who started on first, if he is still in the play, and whether he is forced.
pub fn from_first(st: &RulesState) -> Option<(u16, bool)> {
    let PlayState::Live(lp) = &st.play else {
        return None;
    };
    let r = lp.runners.iter().find(|r| r.start_base == 1)?;
    Some((r.runner, !r.out && r.forced_to == Some(2) && r.at < 2))
}

impl Force {
    /// `st`: the rules state after `fact`. `t`: the time of the fact.
    pub fn after(st: &RulesState, fact: &Input, t: f64) -> Force {
        Force {
            t,
            on: from_first(st).is_some_and(|r| r.1),
            runner_moved: matches!(
                fact,
                Input::BaseTouched {
                    holding_ball: false,
                    ..
                }
            ),
        }
    }
}

/// Whether the force was on when the man with the ball chose or threw on the tick of `t`. The
/// facts are in the order in which the rules got them, also within a tick.
pub fn force_on(facts: &[Force], t: f64) -> bool {
    facts
        .iter()
        .take_while(|x| x.t < t - DT / 2.0 || x.t < t + DT / 2.0 && !x.runner_moved)
        .last()
        .is_some_and(|x| x.on)
}

/// When the force ended: the runner got to second, he was out, the batter was out behind him, or
/// the play was over.
pub fn force_end(facts: &[Force]) -> Option<f64> {
    let on = facts.iter().position(|x| x.on)?;
    facts[on..].iter().find(|x| !x.on).map(|x| x.t)
}

/// Whether he let the ball go for another base than second. A run there is no release, and a
/// throw with no base on record is not counted.
pub fn sent_elsewhere(sent: Option<(f64, u8)>) -> bool {
    sent.is_some_and(|s| matches!(s.1, 1 | 3 | 4))
}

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
    /// A throw to second when the runner was there already, was out, or was forced no more.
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
    /// Worth the most, but with two out he settled on the routine out at first. The trace has a
    /// row for that.
    TwoOutRoutine,
    /// The same, but he settled it as he set off with the ball. The table gives it, no row does.
    TwoOutInferred,
    /// Worth the most, but a pitcher wants 0.7 s in hand there.
    PitcherCaution,
    /// Worth the most, but he was already running to another bag and the gain was small.
    KeptCarry,
    /// It would have won by what the trace shows, or the trace does not show enough. The reason
    /// is uncertain.
    Unexplained,
}

/// Whether he weighed the force at second when he committed.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum View {
    Chose,
    Rejected(Why),
    /// The force had ended when he committed: the runner was at second or out, or the batter was
    /// out behind him.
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
    /// The force was on just after he secured the ball. He can end it himself on the same tick, if
    /// he is at a bag.
    pub forced: bool,
    /// The force on that runner after each fact of the play, in order.
    pub force: &'a [Force],
    /// Before he let the ball go: he made the force at second, tagged the runner from first, or
    /// put the batter out at first.
    pub own_second: bool,
    pub tagged: Option<f64>,
    pub own_first: bool,
    /// He put out another man.
    pub other_out: bool,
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
    /// The throw for that force in the same table, also when he ran there or chose another play.
    pub throw: Option<&'a choice_trace::OptionEstimate>,
    /// His table on the tick he let the ball go, and the throw for that force in it. He can
    /// commit first and wait, so it can be later than `at`.
    pub release: Option<&'a choice_trace::Choice>,
    pub release_throw: Option<&'a choice_trace::OptionEstimate>,
    pub taken: Option<&'a choice_trace::OptionEstimate>,
}

fn sure(p: Option<f64>) -> f64 {
    p.unwrap_or(0.0)
}

/// The trace's rows for this possession, up to `end`.
fn rows<'a>(h: &Hold<'a>, end: f64) -> Vec<&'a choice_trace::Choice> {
    h.choices
        .iter()
        .filter(|c| c.holder == h.holder && (c.possession - h.gather).abs() < DT / 2.0)
        .filter(|c| c.t <= end + DT / 2.0)
        .collect()
}

pub fn decide<'a>(h: &Hold<'a>) -> Decision<'a> {
    // A tag ends the choice about this runner, whatever he threw later.
    let sent = h.sent.map_or(f64::INFINITY, |s| s.0);
    let end = h.tagged.filter(|_| !h.own_second).unwrap_or(sent);
    let over = |t: f64| !force_on(h.force, t);
    let rows = rows(h, end);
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
        // A run to second after he put the batter out is a run to tag, not for the force.
        let run = last_carry.filter(|c| !(c.base == 2 && h.other_out && over(c.t)));
        match (h.sent, run.map(|c| c.base)) {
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
    let throw_in = |c: Option<&'a choice_trace::Choice>| {
        c.and_then(|c| c.options.iter().find(|o| here(o) && o.kind == "throw"))
    };
    let release = rows
        .iter()
        .find(|c| {
            matches!(c.action, "throw" | "return")
                && h.sent.is_some_and(|s| (c.t - s.0).abs() < DT / 2.0)
        })
        .copied();
    let view = match (at, second) {
        // He can choose second and then tag the runner on the way.
        _ if chose || taken.as_ref().is_some_and(here) => View::Chose,
        (None, _) => View::NoRecord,
        (Some(c), None) if over(c.t) => View::ForceOver,
        (Some(_), None) => View::NotWeighed,
        (Some(c), Some(_)) => View::Rejected(why(h, &rows, c)),
    };
    Decision {
        act,
        gave_up: (view != View::Chose || act == Act::ThrowSecond) && carried(2).is_some(),
        view,
        at,
        second,
        throw: throw_in(at),
        release,
        release_throw: throw_in(release),
        taken,
    }
}

/// The bag he was on his way to with the ball at row `c` (`carry_to`). A run on the tick before
/// sets it and any other play clears it. With a gap after a run the trace does not say.
fn running_to(rows: &[&choice_trace::Choice], c: &choice_trace::Choice) -> Vec<Option<u8>> {
    let was = rows.iter().rev().find(|x| x.until < c.t);
    match was {
        Some(x) if x.action == "carry" && c.t - x.until < 1.5 * DT => vec![Some(x.base)],
        Some(x) if x.action == "carry" => vec![None, Some(x.base)],
        _ => vec![None],
    }
}

/// With two out, the force that a fielder has settled on (`two_out_base`), worked out from the
/// rows up to one of them and never from the play that this row says he took, but for `decide`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Settled {
    /// No such choice is in force: he lacks one of the two outs, the one at first is not routine,
    /// or he let the ball go with no `decide` row.
    No,
    /// A `decide` row names it. The game writes one when he is ready to throw and settles it.
    Recorded(u8),
    /// He settled as he set off with the ball, which writes no `decide` row. This is what the
    /// rule gives on that row, if he had settled nothing before.
    Inferred(u8),
    /// This report cannot resolve it. A soft toss can change the sum, a pitcher can have settled
    /// while he held the ball, or the `decide` row names a play that is neither of the two forces.
    Unknown,
}

fn forces(c: &choice_trace::Choice, b: u8) -> impl Iterator<Item = &choice_trace::OptionEstimate> {
    c.options.iter().filter(move |o| o.force && o.base == b)
}

/// What the live rule settles on in this table while the choice is open: first, unless the force
/// at second is routine too and half a second sooner. `Some(None)`: no such choice. `None`: a
/// soft toss is possible and can change the answer.
pub fn open_choice(c: &choice_trace::Choice) -> Option<Option<u8>> {
    let sooner = ChoiceParams::default().two_out_force_sooner_s;
    // The earliest routine out at a base: what the table gives, and the least it can be.
    let soonest = |b: u8| {
        let longest = if b == 2 || c.holder & 0x7f == 3 {
            LONG_TOSS_M
        } else {
            TOSS_M
        };
        let sure = || forces(c, b).filter(|o| hand(o) >= SAFE_MARGIN_S);
        let at = sure().map(|o| o.ball_at).min_by(f64::total_cmp)?;
        let soft = sure().any(|o| o.kind == "throw" && o.distance <= longest);
        Some((if soft { f64::NEG_INFINITY } else { at }, at))
    };
    if c.outs != 2 || ![1, 2].iter().all(|b| forces(c, *b).any(playable)) {
        return Some(None);
    }
    let Some(first) = soonest(1) else {
        return Some(None);
    };
    let Some(second) = soonest(2) else {
        return Some(Some(1));
    };
    if second.1 + sooner <= first.0 {
        Some(Some(2))
    } else if second.0 + sooner > first.1 {
        Some(Some(1))
    } else {
        None
    }
}

/// Carries the two-out choice forward from the gather to row `c`.
pub fn settled(rows: &[&choice_trace::Choice], c: &choice_trace::Choice) -> Settled {
    // He settles once in a possession. A pitcher who holds a ball hit back to him settles too,
    // and no row says so.
    let silent = c.holder & 0x7f == 1;
    let mut kept: Option<Settled> = None;
    for x in rows {
        let both = x.outs == 2 && [1, 2].iter().all(|b| forces(x, *b).any(playable));
        let new = match x.action {
            "decide" => match x.selected_option.and_then(|i| x.options.get(i)) {
                Some(o) if o.force && matches!(o.base, 1 | 2) => Settled::Recorded(o.base),
                _ => Settled::Unknown,
            },
            _ if silent => Settled::Unknown,
            "carry" => match open_choice(x) {
                Some(None) => Settled::No,
                Some(Some(b)) => Settled::Inferred(b),
                None => Settled::Unknown,
            },
            "throw" | "return" => Settled::No,
            // Another kind of row settles nothing.
            _ => Settled::Unknown,
        };
        let settles = matches!(x.action, "decide" | "carry" | "throw" | "return");
        let now = if settles {
            *kept.get_or_insert(new)
        } else {
            kept.unwrap_or(new)
        };
        if core::ptr::eq(*x, c) {
            return if both { now } else { Settled::No };
        }
    }
    Settled::Unknown
}

/// The filters of the live choice (`holder_act`) that the trace does not record as such.
#[derive(Clone, Copy, Default)]
struct Filters {
    /// The pitcher's caution at second.
    caution: bool,
    /// With two out, the force he settled on (`two_out_base`): the other one is set aside.
    settled: Option<u8>,
    /// The bag he is on his way to with the ball.
    running: Option<u8>,
}

fn playable(o: &choice_trace::OptionEstimate) -> bool {
    sure(o.p_out) > RACE_MIN_P
}

/// The time he has in hand, s.
fn hand(o: &choice_trace::OptionEstimate) -> f64 {
    o.runner_at - o.ball_at
}

/// A throw to second that a pitcher leaves when another play is on.
fn careful(h: &Hold<'_>, c: &choice_trace::Choice, o: &choice_trace::OptionEstimate) -> bool {
    h.holder & 0x7f == 1
        && c.outs < 2
        && !h.second_taken
        && o.force
        && o.base == 2
        && o.kind == "throw"
        && hand(o) < P_FORCE_SECOND_SURE_S
}

/// The live selection (`holder::pick` and the filters round it) played again on one table: the
/// band of near ties is measured from the best play that is left, times that play's weight. `None`
/// also when a value or weight is missing.
fn select(h: &Hold<'_>, c: &choice_trace::Choice, f: Filters) -> Option<usize> {
    let other_play = c.options.iter().any(|o| playable(o) && !careful(h, c, o));
    let left: Vec<(usize, &choice_trace::OptionEstimate, f64)> = c
        .options
        .iter()
        .enumerate()
        .filter(|(_, o)| playable(o) && !(f.caution && other_play && careful(h, c, o)))
        .filter(|(_, o)| {
            f.settled
                .is_none_or(|b| !(o.force && o.base != b && matches!(o.base, 1 | 2)))
        })
        .map(|(i, o)| Some((i, o, o.value?)))
        .collect::<Option<_>>()?;
    let mut best = *left.first()?;
    for &x in &left[1..] {
        if x.2 > best.2 {
            best = x;
        }
    }
    let band = NEAR_TIE_VALUE * best.1.weight?;
    let mut won: Option<(usize, &choice_trace::OptionEstimate, f64)> = None;
    for &x in left.iter().filter(|x| best.2 - x.2 <= band) {
        let order = |o: &choice_trace::OptionEstimate| (o.kind == "carry", hand(o));
        if won.is_none_or(|w| order(x.1) > order(w.1)) {
            won = Some(x);
        }
    }
    let won = won?;
    let gain = KEEP_CARRY_VALUE * won.1.weight?;
    let on = |x: &&(usize, &choice_trace::OptionEstimate, f64)| {
        x.1.kind == "carry" && Some(x.1.base) == f.running && won.2 - x.2 <= gain
    };
    Some(left.iter().find(on).unwrap_or(&won).0)
}

/// What the result of playing the live choice again rests on.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Basis {
    /// The table and the runs before it. A two-out choice made no difference.
    Table,
    /// A two-out choice that a `decide` row names made the difference.
    Recorded(u8),
    /// A two-out choice that only the table gives made the difference.
    Inferred(u8),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Replay {
    /// The live choice, played again, takes the play that the row says he took.
    Same(Basis),
    Differs(Basis),
    /// The trace does not hold enough to say what the rule gives.
    Unknown,
}

/// Plays the live choice again on row `c`: first what he had settled, then the selection, and
/// only then a look at what he took.
pub fn replay(h: &Hold<'_>, rows: &[&choice_trace::Choice], c: &choice_trace::Choice) -> Replay {
    let runs = running_to(rows, c);
    let pick = |settled: Option<u8>| {
        let mut all = runs.iter().map(|&running| {
            let f = Filters {
                caution: true,
                settled,
                running,
            };
            select(h, c, f)
        });
        let one = all.next()?;
        all.all(|x| x == one).then_some(one)
    };
    let (plain, first, second) = (pick(None), pick(Some(1)), pick(Some(2)));
    let by = |b: u8| if b == 1 { first } else { second };
    let (won, basis) = match settled(rows, c) {
        Settled::No => (plain, Basis::Table),
        Settled::Recorded(b) | Settled::Inferred(b) if by(b) == plain => (plain, Basis::Table),
        Settled::Recorded(b) => (by(b), Basis::Recorded(b)),
        Settled::Inferred(b) => (by(b), Basis::Inferred(b)),
        Settled::Unknown if first == plain && second == plain => (plain, Basis::Table),
        Settled::Unknown => (None, Basis::Table),
    };
    match won {
        None => Replay::Unknown,
        Some(i) if i == c.selected_option => Replay::Same(basis),
        Some(_) => Replay::Differs(basis),
    }
}

/// One row of this possession in which he took a play: when, what playing it again gives, and on
/// a `decide` row the base it names with what `open_choice` gives there.
pub struct Played {
    pub t: f64,
    pub replay: Replay,
    pub decided: Option<(Settled, Option<Option<u8>>)>,
}

pub fn played(h: &Hold<'_>) -> Vec<Played> {
    let rows = rows(h, h.sent.map_or(f64::INFINITY, |s| s.0));
    rows.iter()
        .filter(|c| c.selected_option.is_some())
        .map(|c| Played {
            t: c.t,
            replay: replay(h, &rows, c),
            decided: (c.action == "decide").then(|| (settled(&rows, c), open_choice(c))),
        })
        .collect()
}

/// Why his play at second lost, by playing the live selection again with and without each rule.
fn why(h: &Hold<'_>, rows: &[&choice_trace::Choice], c: &choice_trace::Choice) -> Why {
    let here = |o: &choice_trace::OptionEstimate| o.runner == h.runner && o.base == 2 && o.force;
    if !c.options.iter().any(|o| here(o) && playable(o)) {
        return Why::NoChance;
    }
    let free = Filters::default();
    let Some(won) = select(h, c, free) else {
        return Why::Unexplained;
    };
    if !here(&c.options[won]) {
        // It loses without any rule but the values. Was it inside the band?
        let best = |keep: &dyn Fn(&choice_trace::OptionEstimate) -> bool| {
            let of = c.options.iter().filter(|o| playable(o) && keep(o));
            of.max_by(|a, b| sure(a.value).total_cmp(&sure(b.value)))
        };
        let (Some(top), Some(second)) = (best(&|_| true), best(&here)) else {
            return Why::Unexplained;
        };
        let near =
            sure(top.value) - sure(second.value) <= NEAR_TIE_VALUE * top.weight.unwrap_or(0.0);
        return if near { Why::NearTie } else { Why::WorthLess };
    }
    let took = |f: Filters| c.selected_option.is_some() && select(h, c, f) == c.selected_option;
    let caution = Filters {
        caution: true,
        ..free
    };
    let first = Filters {
        settled: Some(1),
        ..caution
    };
    if took(caution) {
        return Why::PitcherCaution;
    }
    match settled(rows, c) {
        Settled::Recorded(1) if took(first) => return Why::TwoOutRoutine,
        Settled::Inferred(1) if took(first) => return Why::TwoOutInferred,
        Settled::Unknown => return Why::Unexplained,
        _ => {}
    }
    match running_to(rows, c)[..] {
        [running] if running.is_some() && took(Filters { running, ..caution }) => Why::KeptCarry,
        _ => Why::Unexplained,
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

/// `until`: when the force ended. What he does later is not his run to cover for it.
/// The trace starts when the jobs are given, so `job_at` and `moved_at` cannot be before that.
/// A tick records his place after his step, and the play uses that place one tick later. So
/// `reach_at` and `touch_at` are one tick after the record, and only count if that is not after
/// `until`. `job_at` and `moved_at` are the tick on which he was given the job and set off.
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
        let usable = x.t + DT;
        if usable > until + DT * 1e-3 {
            continue;
        }
        if d <= RECEIVE_REACH_M && c.reach_at.is_none() {
            c.reach_at = Some(usable);
            let straight = c.from_m - RECEIVE_REACH_M;
            c.route = (straight > 1.0).then(|| ran / straight);
        }
        if d <= BAG_TOUCH_M {
            c.touch_at = c.touch_at.or(Some(usable));
        }
    }
    Some(c)
}

/// One of the two middle infielders while a ball is fielded: where he stood, and his jobs.
#[derive(Clone, Debug, PartialEq)]
pub struct MiddleMan {
    /// 3 for the second baseman, 5 for the shortstop (position number less one).
    pub i: usize,
    /// From the middle of second when the trace starts, and when the ball was gathered, m.
    pub start_m: f64,
    pub gather_m: Option<f64>,
    /// He was going for the ball at some time up to the gather.
    pub chased: bool,
    /// Each new job with its time, as `job_trace` numbers them (1: the ball, 12: second).
    pub jobs: Vec<(f64, u8)>,
}

/// The two middle infielders, the one who started nearer second first. `gather`: when the ball was
/// gathered. `until`: when the force ended.
pub fn middle_men(ticks: &[job_trace::Tick], gather: f64, until: f64) -> Option<[MiddleMan; 2]> {
    let bag = base_pos(2);
    let gap = |p: Vec3| (p.x - bag.x).hypot(p.y - bag.y);
    let first = ticks.first()?;
    // The play at `gather` uses the places recorded a tick before.
    let then = ticks.iter().rfind(|x| x.t < gather - DT / 2.0);
    let man = |i: usize| {
        let mut jobs: Vec<(f64, u8)> = Vec::new();
        for x in ticks.iter().take_while(|x| x.t <= until) {
            if jobs.last().is_none_or(|j| j.1 != x.job[i]) {
                jobs.push((x.t, x.job[i]));
            }
        }
        MiddleMan {
            i,
            start_m: gap(first.pos[i]),
            gather_m: then.map(|x| gap(x.pos[i])),
            chased: jobs.iter().any(|j| j.1 == 1 && j.0 < gather - DT / 2.0),
            jobs,
        }
    };
    let (two, short) = (man(3), man(5));
    Some(if short.start_m < two.start_m {
        [short, two]
    } else {
        [two, short]
    })
}
