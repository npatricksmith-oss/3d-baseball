//! Read-only record of who stood in each outfielder's throw, for `examples/relay_probe.rs`.
//! Off by default, thread-local, and cannot feed information back to the players.
use bb_math::Vec3;
use std::cell::{Cell, RefCell};

/// One throw by an outfielder, at the moment he lets it go.
#[derive(Clone, Copy, Debug)]
pub struct Throw {
    pub play: u32,
    pub t: f64,
    /// Zero-based position: 6 left, 7 centre, 8 right.
    pub by: usize,
    pub from: Vec3,
    /// His arm, m/s.
    pub arm: f64,
    /// The base the throw is for.
    pub base: u8,
    /// Thrown to the cutoff or relay man.
    pub relay: bool,
    /// The ball had been caught in the air.
    pub caught: bool,
    /// The infield lined up as for a deep ball.
    pub deep: bool,
    /// The man with the cutoff job (zero-based), the base he lined up for, and how far he was
    /// from his spot, m.
    pub man: Option<(usize, u8, f64)>,
    /// A runner was on his way to that base.
    pub contested: bool,
    pub outs: u8,
}

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
    static RECORDS: RefCell<Vec<Throw>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn enabled() -> bool {
    ON.with(Cell::get)
}

pub(super) fn push(throw: Throw) {
    RECORDS.with_borrow_mut(|r| r.push(throw));
}

/// Run `f` and return the outfielders' throws in it.
pub fn capture<T>(f: impl FnOnce() -> T) -> (T, Vec<Throw>) {
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            ON.with(|on| on.set(false));
            RECORDS.with_borrow_mut(Vec::clear);
        }
    }
    ON.with(|on| assert!(!on.replace(true), "nested capture"));
    let _guard = Guard;
    let result = f();
    let throws = RECORDS.with_borrow_mut(core::mem::take);
    (result, throws)
}
