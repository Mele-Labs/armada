//! The spend cap on the review tools a Job's rule runs on one pull request, and the owner letting held runs go on.
//! `docs/concepts/pull-review.md`, *Agent runs*; `docs/practices/protocol/the-checks-a-rule-runs-on-a-pull-request.md`.
//!
//! **What counts is every run kept for the pull request**, the ones he pressed by hand included, as the cost each
//! run recorded. At or past the rule's `cap_cents` a run the rule would start is kept in its set with no run, and
//! the set is `held_at_cap`. **A release lasts until the next push**: it is kept with the head it was given at, and a
//! start at any other head is held again.

use std::sync::Arc;

use api::Refusal;
use ipc::{ChecksStarted, ReleaseCheckCap};

use crate::daemon::Fleet;

/// Micros of a dollar in a cent.
const MICROS_A_CENT: u64 = 10_000;

/// An amount of micros of a dollar as he reads it, `$1.25`.
fn dollars(micros: u64) -> String {
    format!("${}.{:02}", micros / 1_000_000, (micros % 1_000_000) / MICROS_A_CENT)
}

impl Fleet {
    /// Why a run the rule would start on pull request `number` at `head` waits for the owner, or `None` where it
    /// may start: the rule names no cap, the runs kept cost less, or he let them go on at this head.
    pub async fn check_capped(&self, job: &str, manifest: &str, number: u64, head: &str) -> Option<String> {
        let store = self.store().lock().await;
        let cap = u64::from(self.review_rule_of(&store, job)?.cap_cents?) * MICROS_A_CENT;
        let spent: u64 = store.review_runs(manifest, number).unwrap_or_default().iter().filter_map(|run| run.cost_micros).sum();
        if spent < cap {
            return None;
        }
        if store.check_cap_released(manifest, number).ok().flatten().as_deref() == Some(head) {
            return None;
        }
        Some(format!("held at the cap: the review runs on #{number} have cost {} of its {}, and the owner can let them go on", dollars(spent), dollars(cap)))
    }

    /// `release_check_cap`: the runs held on a pull request go on, at the head the forge says now, and any the rule
    /// starts before the next push do too. Answers what started.
    pub async fn check_cap_released(self: &Arc<Self>, release: ReleaseCheckCap) -> Result<ChecksStarted, Refusal> {
        let manifest = self.check_repository_of(&release.repository).await?;
        let number = release.number;
        let Some(head) = self.pull_head(&manifest, number).await else {
            return Err(self.act_refused(format!("the forge would not say where #{number} stands, so nothing was let go")));
        };
        let held = {
            let mut store = self.store().lock().await;
            store.release_check_cap(&manifest, number, &head).map_err(|why| self.ledger_fault(why))?;
            let mut held = Vec::new();
            for set in store.check_sets_of_pull(&manifest, number).map_err(|why| self.ledger_fault(why))? {
                let tools = store.check_tools_held(set.id).map_err(|why| self.ledger_fault(why))?;
                if !tools.is_empty() {
                    store.release_check_tools(set.id).map_err(|why| self.ledger_fault(why))?;
                    // Raised again below from what stands, or once what was let go has ended.
                    store.drop_check_card(&set.session_id, &manifest, number).map_err(|why| self.ledger_fault(why))?;
                    held.push((set, tools));
                }
            }
            held
        };
        let mut out = ChecksStarted { number, head: None, tools: Vec::new(), refused: Vec::new() };
        for (set, tools) in held {
            let started = self.check_tools_started(&set.session_id, &manifest, number, &tools, set.rerun).await;
            out.head = started.set.map(|kept| kept.head).or(out.head);
            out.tools.extend(started.tools);
            out.refused.extend(started.refused);
            self.check_card_kept(&set.session_id, &manifest, number).await;
        }
        Ok(out)
    }
}
