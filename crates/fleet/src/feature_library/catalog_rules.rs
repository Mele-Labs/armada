//! His reasons for how a project's catalog is shaped: Fleet's half. `fleet_feature_library::catalog_rules` keeps and lists the rules;
//! what stays here is placing a call in a project Fleet holds, and a project's session's own act.

use api::Refusal;
use ipc::{CatalogRuleKept, CatalogRules, DropCatalogRule, RejectInCatalog};

use crate::daemon::Fleet;

pub use fleet_feature_library::catalog_rules::*;

impl Fleet {
    /// `list_catalog_rules`.
    pub(super) async fn catalog_rules_listed(&self, project: String) -> Result<CatalogRules, Refusal> {
        let project = self.asked_project(&project)?;
        self.feature_library().catalog_rules_listed(project).await
    }

    /// `drop_catalog_rule`.
    pub(super) async fn catalog_rule_dropped(&self, caller: Option<api::Caller>, drop: DropCatalogRule) -> Result<CatalogRules, Refusal> {
        self.owner_or_operator_called(caller)?;
        let project = self.asked_project(&drop.project)?;
        self.feature_library().catalog_rule_dropped(project, drop).await
    }

    /// `reject_in_catalog`. **Keeps a rule and changes nothing else.**
    pub(super) async fn catalog_rejected(&self, caller: Option<api::Caller>, reject: RejectInCatalog) -> Result<CatalogRuleKept, Refusal> {
        self.owner_or_operator_called(caller)?;
        let project = self.asked_project(&reject.project)?;
        self.feature_library().catalog_rejected(project, reject).await
    }
}
