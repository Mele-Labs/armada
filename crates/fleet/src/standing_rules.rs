//! Standing rules: Fleet keeps what the person or a Job wants every Job to follow, tells each live
//! Job each rule once on its next turn, and gives a Job the active list as it starts.
//!
//! **Told once per (rule, Job)**, kept in the store. A retired rule is never told, and a Job that
//! started with a rule in its note is not told it again. No build and no message is made per Job.

use std::sync::Arc;

use api::{Refusal, StandingRulesKept};
use ipc::{AddStandingRule, RetireStandingRule, StandingRuleView, StandingRules, WireError};
use store::StandingRule;

use crate::daemon::Fleet;

const EMPTY: &str = "fleet.standing_rule_empty";
const NO_SUCH: &str = "fleet.no_such_standing_rule";

fn viewed(rule: StandingRule) -> StandingRuleView {
    StandingRuleView { id: rule.id, text: rule.text, added_by: rule.added_by, added_at: rule.added_at, retired_at: rule.retired_at }
}

/// The words a Job reads: one line for each rule.
fn said(rules: &[StandingRule]) -> String {
    let head = if rules.len() == 1 { "A standing rule, set for every Job:" } else { "Standing rules, set for every Job:" };
    let lines: Vec<String> = rules.iter().map(|rule| format!("- {}", rule.text)).collect();
    format!("{head}\n{}", lines.join("\n"))
}

impl StandingRulesKept for Fleet {
    async fn add_standing_rule(&self, add: AddStandingRule) -> Result<StandingRuleView, Refusal> {
        let text = add.text.trim().to_string();
        if text.is_empty() {
            return Err(Refusal::Unacceptable(WireError::raised(EMPTY, "a standing rule needs words".to_string(), self.run_id())));
        }
        let (id, now) = (self.minted(), self.now());
        let by = add.added_by.filter(|one| !one.trim().is_empty()).unwrap_or_else(|| "person".to_string());
        self.store().lock().await.add_standing_rule(&id, &text, &by, &now).map_err(|why| self.ledger_fault(why))?;
        Ok(StandingRuleView { id, text, added_by: by, added_at: now.as_str().to_string(), retired_at: None })
    }

    async fn retire_standing_rule(&self, retire: RetireStandingRule) -> Result<StandingRuleView, Refusal> {
        let now = self.now();
        let mut store = self.store().lock().await;
        if !store.retire_standing_rule(&retire.id, &now).map_err(|why| self.ledger_fault(why))? {
            let why = format!("no standing rule `{}` is active", retire.id);
            return Err(Refusal::NotFound(WireError::raised(NO_SUCH, why, self.run_id())));
        }
        let rule = store.standing_rule(&retire.id).map_err(|why| self.ledger_fault(why))?;
        rule.map(viewed).ok_or_else(|| Refusal::NotFound(WireError::raised(NO_SUCH, "the rule is gone".to_string(), self.run_id())))
    }

    async fn list_standing_rules(&self) -> Result<StandingRules, Refusal> {
        let rules = self.store().lock().await.list_active_standing_rules().map_err(|why| self.ledger_fault(why))?;
        Ok(StandingRules { rules: rules.into_iter().map(viewed).collect() })
    }
}

impl Fleet {
    /// The active rules as a note for a Job's start, each kept as told to it, so the pass does not
    /// tell it again. `None` where no rule is active.
    pub async fn standing_rules_note(&self, session: &str) -> Option<String> {
        let now = self.now();
        let mut store = self.store().lock().await;
        let rules = store.list_active_standing_rules().ok().filter(|rules| !rules.is_empty())?;
        for rule in &rules {
            let _ = store.keep_standing_rule_told(session, &rule.id, &now);
        }
        Some(said(&rules))
    }

    /// Tell each live Job the active rules it was not told, as one notice, and keep that it was.
    /// **A Job that is paused, or has not started, is left for a later pass.**
    pub async fn standing_rules_told(self: &Arc<Self>) {
        let mut owed: Vec<(String, Vec<StandingRule>)> = Vec::new();
        {
            let store = self.store().lock().await;
            if store.list_active_standing_rules().map_or(true, |rules| rules.is_empty()) {
                return;
            }
            let live = store::SessionSearch { manifest_id: None, state: Some(store::SessionState::Live), text: None };
            for one in store.find_sessions(&live).unwrap_or_default() {
                let Some(hosting) = store.hosting(&one.id).ok().flatten() else { continue };
                if hosting.operator || hosting.paused_at.is_some() || !hosting.ran {
                    continue;
                }
                let untold = store.standing_rules_untold(&one.id).unwrap_or_default();
                if !untold.is_empty() {
                    owed.push((one.id, untold));
                }
            }
        }
        for (id, rules) in owed {
            if matches!(self.told_informing_by_fleet(&id, &said(&rules), ipc::Notice::StandingRule).await, Ok(true)) {
                let now = self.now();
                let mut store = self.store().lock().await;
                for rule in &rules {
                    let _ = store.keep_standing_rule_told(&id, &rule.id, &now);
                }
            }
        }
    }
}
