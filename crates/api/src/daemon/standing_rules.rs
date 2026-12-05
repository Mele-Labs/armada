//! Standing rules: what the person or a Job wants every Job to follow, kept in Fleet's store.
//!
//! **Its own surface**, for [`Requests`](super::Requests)' reason.

use std::future::Future;

use ipc::{AddStandingRule, RetireStandingRule, StandingRuleView, StandingRules};

use crate::daemon::Refusal;

#[api_twin::twin]
pub trait StandingRulesKept: Send + Sync + 'static {
    /// `add_standing_rule` — keep a rule. [`Refusal::Unacceptable`] for empty words.
    fn add_standing_rule(&self, add: AddStandingRule) -> impl Future<Output = Result<StandingRuleView, Refusal>> + Send;

    /// `retire_standing_rule` — [`Refusal::NotFound`] for a rule not kept or retired already.
    fn retire_standing_rule(&self, retire: RetireStandingRule) -> impl Future<Output = Result<StandingRuleView, Refusal>> + Send;

    /// `list_standing_rules` — the rules not retired, oldest first.
    fn list_standing_rules(&self) -> impl Future<Output = Result<StandingRules, Refusal>> + Send;
}
