//! Opt-in, read-only runner movement trace for the timing probe.
use std::cell::{Cell, RefCell};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Read,
    Air,
    GroundHold,
    Traffic,
    BagHold,
    OtherHold,
    Run,
}

#[derive(Clone, Copy, Debug)]
pub struct Tick {
    pub runner: u16,
    pub t: f64,
    pub s: f64,
    pub signed_mps: f64,
    pub goal: u8,
    pub cause: Cause,
    /// The batted ball has visibly touched the ground or a wall.
    pub ball_down: bool,
}

/// A look from a base a runner was holding (agent-models §6.4, "Looking again from a base").
#[derive(Clone, Copy, Debug)]
pub struct BaseLook {
    pub runner: u16,
    pub t: f64,
    pub base: u8,
    /// He left for the next base.
    pub went: bool,
    /// A runner ahead had not cleared the next base: he waits on him.
    pub waiting: bool,
    /// The ball was in the air on a throw (otherwise held).
    pub ball_thrown: bool,
}

/// A decision on the next base (diagnostic, 2026-12-10 send-home probe): what he believed.
#[derive(Clone, Copy, Debug)]
pub struct Decision {
    pub runner: u16,
    pub t: f64,
    /// The base he decided on (4: home).
    pub next: u8,
    /// His believed time of the ball at that base, tag included, s (game clock).
    pub t_ball: f64,
    /// His believed arrival there, s (game clock).
    pub t_self: f64,
    /// His timing noise on this look, s.
    pub noise: f64,
    /// Choice before the sign, and the final decision.
    pub own_go: bool,
    pub go: bool,
    pub advice: Option<super::CoachAdvice>,
    /// The ball: 0 free, 1 held, 2 thrown.
    pub ball: u8,
    /// The holder's position index (0–8) when held, else 255.
    pub holder: u8,
    /// Decided between bases (a relook), not at a look from or before a bag.
    pub between: bool,
    /// On a throw in the air: his read's base, its arrival there (game clock), whether he
    /// read a relay man; the true throw's base, relay flag and receiver (index 0–8).
    pub read_dest: u8,
    pub read_arrive: f64,
    pub read_relay: bool,
    pub true_to: u8,
    pub true_relay: bool,
    pub true_receiver: u8,
    /// How far from the true ball his look put it (NaN unless thrown), m.
    pub read_off_m: f64,
    /// Seconds since the throw was released (NaN unless thrown).
    pub thrown_for: f64,
    /// On a held ball: when he expects a throw straight to that base to be let go (game clock)
    /// and how long he expects it to fly, s (NaN unless held).
    pub read_release: f64,
    pub read_flight: f64,
}

/// A catch look at a ball in the air (diagnostic, 2026-12-13 catch-read probe): his catch
/// score on this look (look 0 is his first, at contact).
#[derive(Clone, Copy, Debug)]
pub struct CatchLook {
    pub runner: u16,
    pub t: f64,
    pub look: u32,
    pub score: f64,
}

/// A runner's read of the throw that races him back to his base after a catch (diagnostic,
/// #131): what he believed when he chose whether to dive.
#[derive(Clone, Copy, Debug)]
pub struct RetouchLook {
    pub runner: u16,
    pub t: f64,
    pub base: u8,
    /// How far off his base he was, m, and his speed toward it, m/s.
    pub off_m: f64,
    pub back_mps: f64,
    /// When he believed the ball could be at his base, s (game clock).
    pub t_ball: f64,
    /// When he believed he would be back, braking onto the bag, s (game clock).
    pub t_self: f64,
    pub dives: bool,
}

thread_local! {
    static RETOUCH: RefCell<Vec<RetouchLook>> = const { RefCell::new(Vec::new()) };
    static CATCH_LOOKS: RefCell<Vec<CatchLook>> = const { RefCell::new(Vec::new()) };
    static DECISIONS: RefCell<Vec<Decision>> = const { RefCell::new(Vec::new()) };
    static ON: Cell<bool> = const { Cell::new(false) };
    static TICKS: RefCell<Vec<Tick>> = const { RefCell::new(Vec::new()) };
    static LOOKS: RefCell<Vec<BaseLook>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn enabled() -> bool {
    ON.with(Cell::get)
}

pub(super) fn push(tick: Tick) {
    TICKS.with_borrow_mut(|ticks| ticks.push(tick));
}

pub(super) fn push_decision(d: Decision) {
    DECISIONS.with_borrow_mut(|v| v.push(d));
}

pub(super) fn push_catch_look(c: CatchLook) {
    CATCH_LOOKS.with_borrow_mut(|v| v.push(c));
}

pub(super) fn push_retouch(r: RetouchLook) {
    RETOUCH.with_borrow_mut(|v| v.push(r));
}

/// The retouch looks recorded since the last call (only while a capture is on).
pub fn take_retouch_looks() -> Vec<RetouchLook> {
    RETOUCH.with_borrow_mut(core::mem::take)
}

/// The catch looks recorded since the last call (only while a capture is on).
pub fn take_catch_looks() -> Vec<CatchLook> {
    CATCH_LOOKS.with_borrow_mut(core::mem::take)
}

/// The decisions recorded since the last call (only while a capture is on).
pub fn take_decisions() -> Vec<Decision> {
    DECISIONS.with_borrow_mut(core::mem::take)
}

pub(super) fn push_look(look: BaseLook) {
    LOOKS.with_borrow_mut(|looks| looks.push(look));
}

/// The ticks and the base looks of `f`.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Tick>) {
    let (result, ticks, _) = capture_with_looks(f);
    (result, ticks)
}

/// The ticks and the base looks of `f`. Both buffers are cleared when the capture ends,
/// however it ends (a panic included), so nothing from one capture reaches the next.
pub fn capture_with_looks<T>(f: impl FnOnce() -> T) -> (T, Vec<Tick>, Vec<BaseLook>) {
    ON.with(|on| assert!(!on.replace(true), "nested runner capture"));
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            ON.with(|on| on.set(false));
            TICKS.with_borrow_mut(Vec::clear);
            LOOKS.with_borrow_mut(Vec::clear);
            DECISIONS.with_borrow_mut(Vec::clear);
            CATCH_LOOKS.with_borrow_mut(Vec::clear);
            RETOUCH.with_borrow_mut(Vec::clear);
        }
    }
    let _guard = Guard;
    let result = f();
    (result, TICKS.with_borrow_mut(core::mem::take), LOOKS.with_borrow_mut(core::mem::take))
}
