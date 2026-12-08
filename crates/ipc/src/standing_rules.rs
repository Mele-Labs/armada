//! Standing rules: what the person or a Job wants every Job to follow. Fleet keeps them, tells each
//! live Job each one once on its next turn, and gives a new Job the whole active list as it starts.
//! `add_standing_rule`, `retire_standing_rule` and `list_standing_rules` in `crates/ipc/operations/`.

use serde::{Deserialize, Serialize};

/// `add_standing_rule`' body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AddStandingRule {
    /// The rule, in the words a Job reads it in.
    pub text: String,
    /// Who set it: `person` where absent.
    #[serde(default)]
    pub added_by: Option<String>,
}

/// `retire_standing_rule`' body.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RetireStandingRule {
    pub id: String,
}

/// One rule as kept, and `add_standing_rule`' and `retire_standing_rule`' answer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingRuleView {
    pub id: String,
    pub text: String,
    pub added_by: String,
    pub added_at: String,
    /// When it was retired; absent while it is active.
    #[serde(default)]
    pub retired_at: Option<String>,
}

/// `list_standing_rules`' answer: the rules not retired, oldest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StandingRules {
    pub rules: Vec<StandingRuleView>,
}
