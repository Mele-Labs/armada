//! The rows of the harnesses besides the agent CLI in the plan reading Fleet holds.
//! `docs/practices/protocol/each-harness-in-the-plan-reading.md`.
//!
//! **A row is there only while its harness is signed in**: Fleet makes the rows from the sign-in, and
//! a read fills a row that is there and never adds one.

use super::{banded, Hosts};

/// What a restarted Fleet kept of each row, taken into the rows signed in now that nothing has read.
pub(super) fn restored(rows: &mut [ipc::HarnessUsage], kept: Vec<ipc::HarnessUsage>) {
    for row in rows.iter_mut().filter(|row| row.read_at.is_none()) {
        if let Some(was) = kept.iter().find(|was| was.mark == row.mark) {
            row.windows = banded(was.windows.clone());
            row.spend = was.spend;
            row.read_at = was.read_at.clone();
        }
    }
}

impl Hosts {
    /// The rows made `signed_in`, each `(mark, name, icon, jobs_on)`: a row whose mark still is keeps
    /// what was read of it. The agent CLI is named beside them while any row is. `Some` of the reading
    /// where that moved it.
    pub fn harnesses_signed_in(&self, signed_in: Vec<(ipc::HarnessMark, String, String, String)>) -> Option<ipc::PlanUsage> {
        let mut held = self.plan.lock().expect("the reading is not held across a panic");
        let rows: Vec<ipc::HarnessUsage> = signed_in
            .into_iter()
            .map(|(mark, name, icon, jobs_on)| match held.harnesses.iter().find(|row| row.mark == mark) {
                Some(row) => ipc::HarnessUsage { name, icon, jobs_on, ..row.clone() },
                None => ipc::HarnessUsage { name, mark, icon, jobs_on, windows: Vec::new(), spend: None, read_at: None },
            })
            .collect();
        let own = adapters::HostedHarness::AgentCli;
        let (agent, agent_icon) = if rows.is_empty() { (String::new(), String::new()) } else { (own.name().to_string(), own.icon().to_string()) };
        if rows == held.harnesses && agent == held.agent {
            return None;
        }
        held.harnesses = rows;
        (held.agent, held.agent_icon) = (agent, agent_icon);
        Some(held.clone())
    }

    /// A read of the harness drawn as `mark`, kept where its row is signed in. `Some` of the reading
    /// where it moved. No windows keeps those held: a turn through a proxy reads none.
    pub fn harness_read(
        &self,
        mark: ipc::HarnessMark,
        windows: Vec<ipc::PlanWindow>,
        spend: Option<ipc::PlanSpend>,
        at: &str,
    ) -> Option<ipc::PlanUsage> {
        let mut held = self.plan.lock().expect("the reading is not held across a panic");
        let row = held.harnesses.iter_mut().find(|row| row.mark == mark)?;
        let windows = banded(windows);
        let moved = (!windows.is_empty() && row.windows != windows) || (spend.is_some() && row.spend != spend);
        if !moved && (row.read_at.is_some() || (windows.is_empty() && spend.is_none())) {
            return None;
        }
        if !windows.is_empty() {
            row.windows = windows;
        }
        if spend.is_some() {
            row.spend = spend;
        }
        row.read_at = Some(ipc::Instant::carried(at));
        Some(held.clone())
    }
}
