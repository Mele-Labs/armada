//! Standing rules, as the fake answers them: each act echoed, and none kept.

use ipc::{AddStandingRule, RetireStandingRule, StandingRuleView, StandingRules};

use super::FakeDaemon;
use crate::{Refusal, StandingRulesKept};

fn view(id: &str, text: &str, retired: bool) -> StandingRuleView {
    StandingRuleView {
        id: id.to_string(),
        text: text.to_string(),
        added_by: "person".to_string(),
        added_at: "2026-12-05T09:00:00.000Z".to_string(),
        retired_at: retired.then(|| "2026-12-05T10:00:00.000Z".to_string()),
    }
}

impl StandingRulesKept for FakeDaemon {
    async fn add_standing_rule(&self, add: AddStandingRule) -> Result<StandingRuleView, Refusal> {
        Ok(view("r1", &add.text, false))
    }

    async fn retire_standing_rule(&self, retire: RetireStandingRule) -> Result<StandingRuleView, Refusal> {
        Ok(view(&retire.id, "kept", true))
    }

    async fn list_standing_rules(&self) -> Result<StandingRules, Refusal> {
        Ok(StandingRules { rules: vec![view("r1", "kept", false)] })
    }
}
