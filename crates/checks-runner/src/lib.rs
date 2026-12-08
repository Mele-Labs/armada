//! Running a Manifest's Checks and Commands.
//!
//! Called with explicitly injected data — a lease id, a worktree path — and
//! **never a live scheduler handle**. That is the whole reason this is a crate:
//! v1's equivalent reached 1,816 lines coupled to the scheduler, the lease
//! table and process-group plumbing, and could not be lifted out. The seam is
//! here so a test with no scheduler can drive the runner.
//!
//! # What is built so far
//!
//! [`run`] executes one Check's command in one worktree under a budget and
//! reports how it ended; [`narrowed`] assembles the command a Check runs
//! against one Drone's own change. One crate because they must agree about
//! quoting — [`narrow`] says why. Commands are not here: nothing may invoke one
//! yet, and a runner with no caller gets used by accident. [`Served`] is a
//! lifetime rather than a third thing — `evidence.serve` is a command line held
//! up while a second runs against it — and it is here because the three process
//! rules are [`run`]'s: no shell, a group of its own, the whole group ended.
//!
//! [`CheckWidth`] is how wide one Check may run and [`resolve_width`] is the
//! `${width}` a Manifest writes it into — a number handed to a runner, never a
//! cap imposed on one. #1444.
//!
//! [`BuildSlots`] is the one pool of compiler jobs every build Fleet starts shares,
//! handed over as a make jobserver rather than as a number each build keeps.
//!
//! [`reached`] is what a change reaches in a Cargo workspace, which both gates
//! — the merge line and Fleet's step gate — narrow over through
//! [`narrowed_over`]. The one Cargo fact either holds, kept apart from
//! [`narrow`], which knows none.
//!
//! [`tests_in`] and [`touched_run`] are what an agent runs when it asks for
//! less than a crate: tests by name, or the tests a change touched, each
//! compiling only the members that hold them. Read off source, not out of
//! cargo, which would build every test binary to answer.
//!
//! [`CheckSlots`] bounds how many Checks run at once across every process, and
//! [`Priority`] lowers agent work's beneath the merge line's.
//!
//! [`split`] is the one splitter in the workspace and is public for that
//! reason. `fleet::drifting` asks whether what a `run` line names is still in
//! the repository, which is the same resolution this crate does before it
//! spawns — so it reads this rather than writing a second one that would agree
//! until the first quoted word.
//!
//! # It decides nothing, but for one thing only this crate can read
//!
//! What comes back is a fact: a code, a signal, an expired budget, or a spawn
//! that never happened. Whether it satisfies a step is `verification`'s — two
//! crates, because the deciding half must be testable without a process and
//! the running half cannot be. [`one_test_ran`] and [`failing_tests`] are the
//! exceptions: one tells a name that matched nothing apart from a pass, the
//! other names every test a run's own summary said failed — both read the
//! runner's own printed words, which only this crate captures at all.

mod build_slots;
mod cargo_lines;
mod failing;
mod holding;
mod matched;
mod named;
mod narrow;
mod priority;
mod reach;
mod run;
mod serving;
mod slots;
mod touched;
mod width;

#[cfg(test)]
mod tests;

pub use cargo_lines::{build_finished_in, compiled_in};
pub use build_slots::{build_cap, compiler_running, keep, offer, offered, BuildSlots, CompilerPool, Settled};
pub use failing::{failing_tests, failing_tests_in};
pub use matched::{one_test_count, one_test_ran, OneTestRan};
pub use named::{one_test_in, tests_in, touched_run, touched_run_with, OneTestRefused, TouchedRun};
pub use narrow::{
    narrowed, narrowed_at_the_gate, narrowed_over, one_test, relative_to_dir, run_changed, Narrowed,
};
pub use priority::{Priority, PRIORITY_ENV};
pub use reach::{reached, Reach};
pub use run::{
    children_cpu, end_group, run, FLEETS_MARK, run_stoppable, run_until, run_words, run_writing, run_writing_with_env, split, Attempt, Output, Stop,
    Writing,
    CAPTURE_LIMIT, GRACE,
};
pub use serving::Served;
pub use slots::{
    already_held, machine_reading, CheckSlots, GateLimits, Held, InUse, LoadWindow, Reading, Short, Standing, Waits, AHEAD_ENV,
    HELD_ENV,
};
pub use touched::{touched, Touched};
pub use width::{resolve_width, CheckWidth, SOLE_TENANT_ENV, WIDTH_ENV};
