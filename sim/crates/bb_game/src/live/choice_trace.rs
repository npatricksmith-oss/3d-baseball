//! Read-only throw/carry commitments, for `examples/throw_choice_probe.rs`.
//! This sink is off by default, thread-local, and cannot feed information back to agents.
use bb_math::Vec3;
use std::cell::{Cell, RefCell};

#[derive(Clone, Debug)]
pub struct RunnerView {
    pub id: u16,
    pub start: u8,
    pub s: f64,
    pub speed: f64,
    pub goal: u8,
    /// Diagnostic audit of internal runner intent, NOT information offered to the
    /// holder. `goal` above is the holder's visible_target estimate.
    pub intended_goal: u8,
    pub out: bool,
    pub scored: bool,
    pub protected_overrun: bool,
}

/// Times are absolute play seconds. `None` means this branch did not calculate it.
/// All rows now come from the same actual carry/throw comparison; no shadow formulas.
#[derive(Clone, Debug)]
pub struct OptionEstimate {
    pub runner: u16,
    pub base: u8,
    pub kind: &'static str,
    pub force: bool,
    pub runner_at: f64,
    pub ball_at: f64,
    pub direct_at: Option<f64>,
    pub via_at: Option<f64>,
    pub set_at: Option<f64>,
    pub receiver: Option<u16>,
    pub receiver_at: Option<f64>,
    pub p_out: Option<f64>,
    pub weight: Option<f64>,
    pub value: Option<f64>,
    pub through: bool,
    pub distance: f64,
    pub second_out_p: Option<f64>,
    pub second_ball_at: Option<f64>,
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub play: u32,
    pub t: f64,
    pub until: f64,
    pub ticks: u32,
    pub holder: u16,
    pub possession: f64,
    pub from: Vec3,
    pub outs: u8,
    pub inning: u8,
    pub batting: usize,
    pub score: [u16; 2],
    /// `carry` and `throw` are weighed out attempts; `return` is no-play control.
    /// The original `near_carry` shortcut and its shadow estimates are retired.
    pub action: &'static str,
    pub base: u8,
    pub through: bool,
    pub runners: Vec<RunnerView>,
    pub selected_option: Option<usize>,
    pub options: Vec<OptionEstimate>,
}

/// Per-runner tag gate evaluated by the simulator at the instant of control (`tag_throw.rs`).
#[derive(Clone, Debug)]
pub struct RunnerTagGate {
    pub runner: u16,
    pub start: u8,
    pub goal: u8,
    pub on_base: bool,
    pub catch_to_tag_s: f64,
    pub tag_s: f64,
    pub tag_ready_at: f64,
    pub tag_reach_m: f64,
    pub tag_dist_m: f64,
    pub runner_pos: [f64; 3],
}

/// Pre-move receiver and ball state captured at the exact instant of `GloveSecured`
/// (before `holder_act` and before `move_fielders`). Ball coordinates stay separate from
/// receiver centre.
#[derive(Clone, Debug)]
pub struct ControlSnap {
    pub play: u32,
    pub t: f64,
    pub possession: f64,
    pub receiver: u16,
    pub pos: [f64; 3],
    pub vel: [f64; 3],
    pub ball_pos: [f64; 3],
    pub ball_vel: [f64; 3],
    pub thrown_to: Option<(u8, bool)>,
    pub tag_gates: Vec<RunnerTagGate>,
}

/// Thrown ball flight trajectory captured at release (`launch_throw`), before any contact,
/// matching first-base zone classification (`bb_cli/src/game_lab/first_base.rs`).
#[derive(Clone, Debug)]
pub struct ThrowFlightSnap {
    pub play: u32,
    pub release_t: f64,
    pub to_base: u8,
    pub planned_receiver: u16,
    pub relay: bool,
    pub from: [f64; 3],
    pub path: bb_physics::flight::Trajectory,
}

/// Glove-rim deflection contact captured in `try_captures`, used to bound pre-contact throw flight.
#[derive(Clone, Debug)]
pub struct RimContactSnap {
    pub play: u32,
    pub t: f64,
    pub fielder: u16,
    pub ball_pos: [f64; 3],
}

/// Full read-only diagnostic trace returned by [`capture_detailed`].
#[derive(Clone, Debug, Default)]
pub struct DetailedTrace {
    pub choices: Vec<Choice>,
    pub controls: Vec<ControlSnap>,
    pub throws: Vec<ThrowFlightSnap>,
    pub rim_contacts: Vec<RimContactSnap>,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static NO_PLAY_ON: Cell<bool> = const { Cell::new(false) };
    static EVENTS_ON: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<Choice>> = const { RefCell::new(Vec::new()) };
    static CONTROLS: RefCell<Vec<ControlSnap>> = const { RefCell::new(Vec::new()) };
    static THROWS: RefCell<Vec<ThrowFlightSnap>> = const { RefCell::new(Vec::new()) };
    static RIMS: RefCell<Vec<RimContactSnap>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn enabled() -> bool {
    ON.with(Cell::get)
}

pub(super) fn no_play_enabled() -> bool {
    ON.with(Cell::get) && NO_PLAY_ON.with(Cell::get)
}

pub(super) fn events_enabled() -> bool {
    ON.with(Cell::get) && EVENTS_ON.with(Cell::get)
}

pub(super) fn push_control(c: ControlSnap) {
    CONTROLS.with_borrow_mut(|v| v.push(c));
}

pub(super) fn push_throw(t: ThrowFlightSnap) {
    THROWS.with_borrow_mut(|v| v.push(t));
}

pub(super) fn push_rim(r: RimContactSnap) {
    RIMS.with_borrow_mut(|v| v.push(r));
}

fn is_mergeable_tick_action(action: &str) -> bool {
    action.contains("carry") || matches!(action, "jog_in" | "clear_slide" | "wait_ready" | "run_on")
}

/// Fast path before allocating `runners` and `options`: if this tick merges into the
/// previous record under the exact same rule as [`push`], extend it in place and return `true`.
#[allow(clippy::too_many_arguments)]
pub(super) fn extend_if_same(
    play: u32,
    t: f64,
    holder: u16,
    possession: f64,
    action: &'static str,
    base: u8,
    outs: u8,
    selected_runner: Option<u16>,
) -> bool {
    if !is_mergeable_tick_action(action) {
        return false;
    }
    RECORDS.with_borrow_mut(|records| {
        if let Some(last) = records.last_mut()
            && (t - last.until) < 1.5 / 60.0
            && last.action == action
            && last.play == play
            && last.holder == holder
            && last.possession == possession
            && last.base == base
            && last.outs == outs
            && last
                .selected_option
                .and_then(|i| last.options.get(i))
                .map(|o| o.runner)
                == selected_runner
        {
            last.until = t;
            last.ticks += 1;
            return true;
        }
        false
    })
}

pub(super) fn push(c: Choice) {
    RECORDS.with_borrow_mut(|records| {
        if let Some(last) = records.last_mut() {
            // Only consecutive ticks merge (one 1/60 s tick apart): a carry or no-play
            // state given up and taken up again shows as two records (Gemini A4 review P2-5).
            if is_mergeable_tick_action(c.action)
                && (c.t - last.until) < 1.5 / 60.0
                && last.action == c.action
                && last.play == c.play
                && last.holder == c.holder
                && last.possession == c.possession
                && last.base == c.base
                && last.outs == c.outs
                && last
                    .selected_option
                    .and_then(|i| last.options.get(i))
                    .map(|o| o.runner)
                    == c.selected_option
                        .and_then(|i| c.options.get(i))
                        .map(|o| o.runner)
            {
                last.until = c.t;
                last.ticks += 1;
                return;
            }
        }
        records.push(c);
    });
}

fn capture_inner<T>(
    include_no_play: bool,
    include_events: bool,
    f: impl FnOnce() -> T,
) -> (T, DetailedTrace) {
    ON.with(|on| assert!(!on.replace(true), "nested choice capture"));
    NO_PLAY_ON.with(|on| on.set(include_no_play));
    EVENTS_ON.with(|on| on.set(include_events));
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            ON.with(|on| on.set(false));
            NO_PLAY_ON.with(|on| on.set(false));
            EVENTS_ON.with(|on| on.set(false));
            RECORDS.with_borrow_mut(Vec::clear);
            CONTROLS.with_borrow_mut(Vec::clear);
            THROWS.with_borrow_mut(Vec::clear);
            RIMS.with_borrow_mut(Vec::clear);
        }
    }
    let _guard = Guard;
    let result = f();
    let trace = DetailedTrace {
        choices: RECORDS.with_borrow_mut(core::mem::take),
        controls: CONTROLS.with_borrow_mut(core::mem::take),
        throws: THROWS.with_borrow_mut(core::mem::take),
        rim_contacts: RIMS.with_borrow_mut(core::mem::take),
    };
    (result, trace)
}

/// Capture a synchronous operation on this thread. No RNG, environment change or
/// simulator mutation. The guard also disables and clears the sink on unwinding.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Choice>) {
    let (res, trace) = capture_inner(false, false, f);
    (res, trace.choices)
}

/// Like [`capture`], but also records read-only infielder no-play decisions
/// (`jog_in`, `clear_slide`, `wait_ready`, `run_on`) with their evaluated options.
/// Existing [`capture`] callers never see these entries.
pub fn capture_with_no_play<T>(f: impl FnOnce() -> T) -> (T, Vec<Choice>) {
    let (res, trace) = capture_inner(true, false, f);
    (res, trace.choices)
}

/// Like [`capture_with_no_play`], and additionally captures read-only pre-move control snapshots
/// (receiver centre/velocity, ball coordinates, and per-runner tag gates), throw flights at
/// release, and glove-rim contacts. No RNG, environment change, or simulator mutation.
pub fn capture_detailed<T>(f: impl FnOnce() -> T) -> (T, DetailedTrace) {
    capture_inner(true, true, f)
}
