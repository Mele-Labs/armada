//! How long the four tables that prune themselves on write keep what they hold. **Fleet says it, as it
//! starts**: the store reads no settings file, so a store nobody told keeps what it always did, which is
//! what the CLI and a test get. The numbers and the argument for each are the settings'
//! `retention.timelineDays`, `retention.macActRunDays`, `retention.vitalsHours` and `retention.requestRuns`.

use crate::open::Store;

/// What each pruning write keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Retention {
    /// Days of timeline, counted from the entry being written.
    pub timeline_days: u32,
    /// Days of the acts this Mac ran for another, counted from the run being kept.
    pub mac_act_run_days: u32,
    /// Hours of the machine's readings, counted from the reading being kept.
    pub vitals_hours: u32,
    /// Runs of one saved request.
    pub request_runs: usize,
}

impl Retention {
    /// What the settings ship with.
    pub const SHIPPED: Retention = Retention { timeline_days: 30, mac_act_run_days: 7, vitals_hours: 24, request_runs: 200 };
}

impl Default for Retention {
    fn default() -> Retention {
        Retention::SHIPPED
    }
}

impl Store {
    /// Prune the timeline, the acts run for another Mac, the readings and the runs of a request to
    /// `retention` from now on. Nothing already kept is cut until the next write to its table.
    pub fn keeping(&mut self, retention: Retention) {
        self.retention = retention;
    }
}
