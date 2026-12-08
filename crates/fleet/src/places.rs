//! The machine's places for Checks: one `checks-at-once` shared by every Job's
//! gate, every Drone's own run, fix drafts and proofs after a merge, across
//! every repository this Fleet serves. #1063.
//!
//! **Whoever is waiting on the answer goes first.** A Drone's mid-step run takes
//! the next free place; a gate and a fix draft follow in the order they asked;
//! a proof after a merge, which nobody waits on, comes last. No ask is passed
//! over more than [`OVERTAKEN_AT_MOST`] times, so a stream of Drones' runs slows
//! a gate and never holds it back for good. **Not every Check costs one
//! place** — `checks.<name>.places` (#1102), clamped by [`Places::ask`] to the
//! limit in force, so a Check wider than it still takes every place there is.
//!
//! A heavy run outside `crate::checking::ran` holds one through [`Room::place`].
//! A join of identical runs (#338) would sit in front of the ask. A place then
//! takes the machine's Check slots too, which `armada check` shares: `CheckSlots`.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use tokio::sync::Notify;

use checks_runner::{CheckSlots, CheckWidth};

use crate::headroom::{Headroom, Machine};

pub use room::Room;

internal! {
mod room;
}

/// How many later asks may take a place ahead of one already waiting, before
/// it goes next whoever else asks. Four Drones' Checks, each cut short at its
/// first failure (#1062), is under one turn of every place at the shipped limit
/// on a machine of ten cores.
pub const OVERTAKEN_AT_MOST: u32 = 4;

/// How many Checks run at once on this machine, across every Job and every
/// repository. **The `settings.checks-at-once` row**, shipped by the
/// composition root and replaced by one a person saves — `crate::limits`.
///
/// **No `Default`**, for [`Concurrency`](crate::Concurrency)'s reason: the
/// shipped number is a decision, and `armada::serve` says what decided it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChecksAtOnce(usize);

impl ChecksAtOnce {
    /// At least one: a gate that could start no Check would never rule.
    pub const fn of(checks: usize) -> ChecksAtOnce {
        ChecksAtOnce(if checks == 0 { 1 } else { checks })
    }

    /// Half the cores, from one to eight. A build or a test suite already
    /// spreads over every core, so a Check past half buys contention rather
    /// than speed; the other half is the Drones'. Eight is the most a save holds.
    pub const fn for_cores(cores: usize) -> ChecksAtOnce {
        let half = cores / 2;
        ChecksAtOnce::of(if half > 8 { 8 } else { half })
    }

    pub const fn get(&self) -> usize {
        self.0
    }
}

/// Who is asking for a place, which decides where it waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asking {
    /// A Drone's own mid-step run: the Drone is waiting on it, and it stops at
    /// its first failure.
    DronesRun,
    /// A step's gate.
    Gate,
    /// One test against main before a fix is drafted. **Beside the gates**: the
    /// Drone that asked hears on a later turn and works on, and main's checkout
    /// may need a whole build first, so neither of the Drones' run's reasons holds.
    FixDraft,
    /// A proof after a merge. Nobody waits on it, and it only writes a record.
    Proof,
    /// Warming a seed's build directories at a new base commit. #1064. Nobody
    /// waits on this the way a Drone waits on its run or a Job on its gate — a
    /// slot leased while it runs simply starts cold (`crate::warm_builds`). **Last of
    /// all, behind a proof**: a proof records a specific Job's outcome, and a
    /// seed only makes some later Job's first Check faster.
    SeedWarmup,
    /// Measuring stale test map edges in an Autopilot bay. Nobody waits on it, and it makes
    /// no seed's first Check faster: **last of all**, beside a warm-up.
    Recording,
    /// What a repository's `when_base_moves:` runs in its checkout. Nobody waits on it:
    /// **last of all**, beside a warm-up.
    BaseMoved,
    /// The Checks that close a plan group's `checks_green` gate. A Job's gate waits on it and no Drone
    /// does: **behind a proof** and ahead of what only makes a later run faster.
    GateChecked,
    /// A Job's pushed commit in the Check bay. The Job waits on its verdict as on a gate's: **beside it**.
    BayChecked,
    /// A car's tests in the train's test lane. His Looks good waits on its verdict as a gate does: **beside it**.
    TrainLane,
}

impl Asking {
    const fn rank(self) -> u8 {
        match self {
            Asking::DronesRun => 0,
            Asking::Gate | Asking::FixDraft => 1,
            Asking::Proof | Asking::GateChecked | Asking::BayChecked | Asking::TrainLane => 2,
            Asking::SeedWarmup | Asking::Recording | Asking::BaseMoved => 3,
        }
    }
}

/// The machine's places, shared by every [`Room`] one Fleet hands out.
#[derive(Clone)]
pub struct Places(Arc<Shared>);

struct Shared {
    state: Mutex<State>,
    /// Told when a place frees or is taken, an ask leaves, or the limit moves.
    changed: Notify,
    /// Every process's slots, taken after a place. `None` in a test.
    slots: Option<CheckSlots>,
}

struct State {
    at_once: ChecksAtOnce,
    /// How wide one command may run, derived from the machine and the Jobs
    /// bound in force. Kept here rather than read at the point of use so the
    /// number is reachable without the roster's lock. #1444.
    width: CheckWidth,
    held: usize,
    /// Counts places given back, so a waiter that found the machine short reads
    /// it again only once something has finished.
    given_back: u64,
    asked: u64,
    waiting: Vec<Waiter>,
}

struct Waiter {
    seq: u64,
    rank: u8,
    overtaken: u32,
    /// How many places this ask wants, already clamped to the limit it joined
    /// the line under. #1102.
    wants: usize,
    /// When it joined the line, for the Vitals page's longest wait.
    since: std::time::Instant,
}

impl State {
    /// The ask whose turn it is: one passed over too often, then by rank, then
    /// by when it asked.
    fn next(&self) -> Option<u64> {
        self.waiting
            .iter()
            .min_by_key(|one| match one.overtaken >= OVERTAKEN_AT_MOST {
                true => (0, 0, one.seq),
                false => (1, one.rank, one.seq),
            })
            .map(|one| one.seq)
    }

    fn take(&mut self, seq: u64) {
        let wants = self
            .waiting
            .iter()
            .find(|one| one.seq == seq)
            .map_or(1, |one| one.wants);
        self.waiting.retain(|one| one.seq != seq);
        for earlier in self.waiting.iter_mut().filter(|one| one.seq < seq) {
            earlier.overtaken += 1;
        }
        self.held += wants;
    }
}

impl Places {
    pub fn of(at_once: ChecksAtOnce) -> Places {
        // **A line of places sharing the machine with nothing**, so nothing
        // divides the width. `Places::sized` is what the composition root
        // builds, knowing the Jobs bound. #1444.
        Places::sized(at_once, CheckWidth::read(1))
    }

    /// A line of places at a width, which is what a Fleet serving several Jobs
    /// at once builds. #1444.
    pub fn sized(at_once: ChecksAtOnce, width: CheckWidth) -> Places {
        Places::on_the_machine(at_once, width, None)
    }

    /// [`Places::sized`], each place also taking the machine's `slots`.
    pub fn on_the_machine(
        at_once: ChecksAtOnce,
        width: CheckWidth,
        slots: Option<CheckSlots>,
    ) -> Places {
        Places(Arc::new(Shared {
            state: Mutex::new(State {
                at_once,
                width,
                held: 0,
                given_back: 0,
                asked: 0,
                waiting: Vec::new(),
            }),
            changed: Notify::new(),
            slots,
        }))
    }

    /// The limit in force.
    pub fn at_once(&self) -> ChecksAtOnce {
        self.state().at_once
    }

    /// Put a saved limit in force. It counts from the next place given out,
    /// and the machine's slots, which `armada check` shares, move with it.
    pub fn limit(&self, at_once: ChecksAtOnce) {
        self.state().at_once = at_once;
        if let Some(slots) = &self.0.slots {
            slots.resize(at_once.get());
        }
        self.0.changed.notify_waiters();
    }

    /// How wide one command may run right now. #1444.
    pub fn width(&self) -> CheckWidth {
        self.state().width
    }

    /// Put a width in force, after a saved Jobs bound moved. It counts from the
    /// next batch that starts; nothing running is re-sized. #1444.
    pub fn widen(&self, width: CheckWidth) {
        self.state().width = width;
    }

    /// How many places are held right now.
    pub fn held(&self) -> usize {
        self.state().held
    }

    /// How many asks wait in the line for a place, and how long the first of them has.
    pub fn waiting(&self) -> (usize, Option<std::time::Duration>) {
        let state = self.state();
        (state.waiting.len(), state.waiting.iter().map(|one| one.since.elapsed()).max())
    }

    /// The machine's Check slots every place also takes, where this Fleet holds them.
    pub fn slots(&self) -> Option<&CheckSlots> {
        self.0.slots.as_ref()
    }

    /// Join the line asking for `wants` places, clamped to what the limit in
    /// force allows right now — so a Check wider than the limit still gets a
    /// turn instead of waiting for room that will never be free. #1102.
    fn ask(&self, asking: Asking, wants: usize) -> Ask {
        let mut state = self.state();
        let seq = state.asked;
        state.asked += 1;
        let wants = wants.max(1).min(state.at_once.get());
        state.waiting.push(Waiter {
            seq,
            rank: asking.rank(),
            overtaken: 0,
            wants,
            since: std::time::Instant::now(),
        });
        Ask {
            places: self.clone(),
            seq,
            short_at: None,
            wants,
            taken: None,
        }
    }

    /// Never held across an `.await`, and nothing panics while holding it.
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One place asked for. **The turn is the `Ask`'s**, so a caller can stop
/// waiting and wait again without losing its position; dropping it leaves the line.
pub struct Ask {
    places: Places,
    seq: u64,
    /// How many places had been given back when the machine last read short.
    short_at: Option<u64>,
    /// How many places this ask takes, clamped at [`Places::ask`]. #1102.
    wants: usize,
    /// The place, kept here while the machine's slots are waited for, so an
    /// ask dropped mid-wait and granted again does not lose it.
    taken: Option<Place>,
}

enum Turn {
    Wait(usize),
    Read(u64),
    Taken,
}

impl Ask {
    fn turn(&self) -> Turn {
        let mut state = self.places.state();
        let held = state.held;
        if state.next() != Some(self.seq) || !may_start(held, self.wants, state.at_once, false) {
            return Turn::Wait(held);
        }
        if may_start(held, self.wants, state.at_once, true) {
            state.take(self.seq);
            return Turn::Taken;
        }
        match self.short_at == Some(state.given_back) {
            true => Turn::Wait(held),
            false => Turn::Read(state.given_back),
        }
    }

    fn took_after_reading(&mut self, short: bool, given_back: u64) -> bool {
        let mut state = self.places.state();
        if state.next() == Some(self.seq) && may_start(state.held, self.wants, state.at_once, short)
        {
            state.take(self.seq);
            return true;
        }
        if short {
            self.short_at = Some(given_back);
        }
        false
    }

    async fn granted(
        &mut self,
        machine: &Arc<dyn Machine>,
        headroom: Headroom,
        mut waiting: impl FnMut(usize),
    ) -> Place {
        if self.taken.is_none() {
            self.taken = Some(self.in_turn(machine, headroom, &mut waiting).await);
        }
        let held = match &self.places.0.slots {
            None => None,
            // Said on the Checks waiting, as a place is. A filesystem that
            // refuses runs the Check without; `armada::serve` tried it at start.
            Some(slots) => slots
                .take(self.wants, |in_use| waiting(in_use.in_use))
                .await
                .ok(),
        };
        let Some(mut place) = self.taken.take() else {
            unreachable!("the place was taken above and nothing between gives it back")
        };
        place.slots = held;
        place
    }

    async fn in_turn(
        &mut self,
        machine: &Arc<dyn Machine>,
        headroom: Headroom,
        waiting: &mut impl FnMut(usize),
    ) -> Place {
        // Its own handle, so the wake can be held while the turn is taken.
        let places = self.places.clone();
        loop {
            let changed = places.0.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            let given_back = match self.turn() {
                Turn::Taken => return self.taken(),
                Turn::Wait(held) => {
                    waiting(held);
                    changed.await;
                    continue;
                }
                Turn::Read(given_back) => given_back,
            };
            let machine = Arc::clone(machine);
            let reading = tokio::task::spawn_blocking(move || machine.read())
                .await
                .ok()
                .flatten();
            let short = reading.is_some_and(|now| headroom.short_of(&now).is_some());
            if self.took_after_reading(short, given_back) {
                return self.taken();
            }
        }
    }

    /// Taken, so whoever is next may have room too.
    fn taken(&self) -> Place {
        self.places.0.changed.notify_waiters();
        Place {
            places: self.places.clone(),
            holds: self.wants,
            slots: None,
        }
    }
}

impl Drop for Ask {
    fn drop(&mut self) {
        let left = {
            let mut state = self.places.state();
            let before = state.waiting.len();
            state.waiting.retain(|one| one.seq != self.seq);
            state.waiting.len() != before
        };
        if left {
            self.places.0.changed.notify_waiters();
        }
    }
}

/// A place held on the machine — or several, for a Check wider than one.
/// Dropping it is the only way it is given back.
#[must_use = "a place is given back the moment it is dropped"]
pub struct Place {
    places: Places,
    holds: usize,
    /// The machine's slots, given back first so a waiter woken below finds
    /// them free.
    slots: Option<checks_runner::Held>,
}

impl Drop for Place {
    fn drop(&mut self) {
        drop(self.slots.take());
        {
            let mut state = self.places.state();
            state.held = state.held.saturating_sub(self.holds);
            state.given_back += 1;
        }
        self.places.0.changed.notify_waiters();
    }
}

/// Whether an ask wanting `wants` places may start beside `held` others,
/// given whether the machine is short: the pure half of [`Room::granted`].
///
/// **Nothing held always starts**, whatever `wants` and `short` say — the
/// clamp in [`Places::ask`] already bounds `wants` to the limit in force, so
/// this is what lets a Check wider than a limit lowered after it clamped
/// still run alone rather than wait for room that will never be free. #1102.
pub fn may_start(held: usize, wants: usize, at_once: ChecksAtOnce, short: bool) -> bool {
    held == 0 || (held + wants <= at_once.get() && !short)
}
