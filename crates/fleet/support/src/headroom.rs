//! A Job held back because the machine has too little left.
//!
//! **The pre-spawn half only.** Every case here is a Job that has not started.
//! A Job that runs out of something while running escalates as
//! `resource_exhausted` and nothing raises that yet — the last case asserts it
//! stays that way, because the cheapest way to conflate the two failures is to
//! make the poll fire on a Job it was never meant to see.
//!
//! **The board and admission are asserted together, never apart.** Each of them
//! alone can pass while the two disagree, which is the drift one predicate
//! exists to prevent.
//!
//! **Over 500 lines, and left as one file.** The parsers, the threshold and the
//! Fleet cases are one claim proved at three depths — a split would put the
//! proof that `df` is read correctly in a different file from the proof that a
//! full disk holds a Job, and it is the pairing that catches a change to
//! either.

use fleet::headroom::{
    disk_free, load_in_use, memory_in_use, Bytes, Headroom, InUse, Machine, Reading,
    Short, Spare, TheMachine,
};

/// The threshold that ships. Every fixture is held against the real one.
pub const SHIPPED: Headroom = Headroom::of(Spare::percent(15), Bytes::gibibytes(10));

/// A machine with room to spare on all three.
pub const PLENTY: Reading = Reading::of(
    InUse::percent(10),
    InUse::percent(20),
    Bytes::gibibytes(500),
);

/// A machine with plenty of everything, and no way to change its mind.
///
/// **What every fixture in this crate but this file's gets.** Reading the real
/// machine in `tests::daemon::fittings` would make every test here pass or fail
/// on whatever else the operator happens to be running.
pub struct Plentiful;

impl Machine for Plentiful {
    fn read(&self) -> Option<Reading> {
        Some(PLENTY)
    }

    fn disk_free_at(&self, _path: &std::path::Path) -> Option<Bytes> {
        Some(PLENTY.disk_free())
    }
}

// ------------------------------------------------------------ against a Fleet

// -------------------------------------------------------- one Fleet, two volumes

// ----------------------------------------------- a person's act, and the queue

