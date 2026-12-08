//! The dials settings.json moves while Fleet runs, held together so one read
//! takes them at one instant.
//!
//! **Shipped, overlaid by saved** — `crate::limits`' rule for every live dial.
//! The composition root hands in what ships as [`Fittings`](crate::daemon::Fittings);
//! a key the file holds replaces its dial at assembly and at every save or
//! hand edit, and a key an environment variable overrides never does, since
//! the variable is already in what was handed in.

use std::time::Duration;

use adapter_traits::{Effort, Model};
use config::settings::{self as keys, Resolved};

use crate::budget::CheckBudget;
use crate::headroom::Polling;
use crate::noticing::Noticing;
use crate::judging::JudgeBudget;

/// Every live dial below the four limits, which `crate::limits` holds under
/// the roster lock instead.
#[derive(Clone, Debug)]
pub struct Tuning {
    pub judge_budget: JudgeBudget,
    pub proposer_budget: JudgeBudget,
    pub budget: CheckBudget,
    pub polling: Polling,
    pub noticing: Noticing,
    pub run_log_retention: Duration,
    pub action_authority: crate::on_your_words::Authority,
    /// Whether a Session may follow a workflow: `features.workflows`.
    pub workflows: bool,
    /// The workflows switched off for the machine and for single repositories: `workflows.off`.
    pub workflows_off: ipc::workflows_off::WorkflowsOff,
    /// Whether a disputed notice starts a review and replies are read for one: `features.disputeReviews`.
    pub dispute_reviews: bool,
    /// Whether the close of a reply is read for an ask: `features.readRepliesForNeeds`.
    pub reads_replies: bool,
    /// Whether a Job may run a quiz: `features.quizzes`.
    pub quizzes: bool,
    /// Whether his messages are sorted and each Job's story kept: `features.jobStory`.
    pub job_story: bool,
    /// Whether each project's feature catalog is kept and handed to Jobs: `features.featureCatalog`.
    pub feature_catalog: bool,
    /// The words of the notices no Job is sent: `features.noticesOff`.
    pub notices_off: Vec<String>,
    /// When the librarian runs, which parts, and its night's model share: `features.librarian*`.
    pub librarian: crate::feature_library::librarian::Librarian,
    pub judge_model: Model,
    pub proposer_model: Model,
    pub retro_model: Model,
    pub standing_rules_bytes: usize,
    /// The words of every prompt a person may override, read when one is built.
    pub prompts: crate::prompts::Prompts,
}

const DAY: u64 = 24 * 60 * 60;

impl Tuning {
    /// These dials with every value the file chose put over them.
    pub fn overlaid_by(&self, settings: &Resolved) -> Tuning {
        let seconds = |key, shipped: Duration| settings.chosen(key).unwrap_or(shipped);
        let days = |key, shipped: Duration| {
            settings.chosen(key).map_or(shipped, |n: i64| Duration::from_secs(u64::try_from(n).unwrap_or(0) * DAY))
        };
        let model = |name, effort, shipped: &Model| -> Model {
            let named: String = settings.chosen(name).unwrap_or_else(|| shipped.as_str().to_string());
            let thinking = settings.chosen(effort).map_or(shipped.effort(), |word: String| effort_of(&word));
            Model::named_at(&named, thinking).unwrap_or_else(|_| shipped.clone())
        };
        Tuning {
            judge_budget: JudgeBudget::of(seconds(keys::JUDGE_SECONDS, self.judge_budget.duration())),
            proposer_budget: JudgeBudget::of(seconds(keys::PROPOSER_SECONDS, self.proposer_budget.duration())),
            budget: CheckBudget::of(seconds(keys::CHECK_SECONDS, self.budget.duration())),
            polling: Polling::every(seconds(keys::RESOURCE_POLL_SECONDS, self.polling.interval())),
            noticing: Noticing::every(seconds(keys::MERGE_NOTICE_SECONDS, self.noticing.interval())),
            run_log_retention: days(keys::RUN_LOG_DAYS, self.run_log_retention),
            action_authority: match settings.chosen(keys::WORDS_CAN_ACT) {
                Some(true) => crate::on_your_words::Authority::Acting,
                Some(false) => crate::on_your_words::Authority::ReadOnly,
                None => self.action_authority,
            },
            workflows: settings.chosen(keys::WORKFLOWS).unwrap_or(self.workflows),
            workflows_off: settings.chosen(keys::WORKFLOWS_OFF).map_or_else(
                || self.workflows_off.clone(),
                |saved| saved.map(|value| ipc::workflows_off::WorkflowsOff::read(&value.to_json_text())).unwrap_or_default(),
            ),
            dispute_reviews: settings.chosen(keys::DISPUTE_REVIEWS).unwrap_or(self.dispute_reviews),
            reads_replies: settings.chosen(keys::READ_REPLIES_FOR_NEEDS).unwrap_or(self.reads_replies),
            quizzes: settings.chosen(keys::QUIZZES).unwrap_or(self.quizzes),
            job_story: settings.chosen(keys::JOB_STORY).unwrap_or(self.job_story),
            feature_catalog: settings.chosen(keys::FEATURE_CATALOG).unwrap_or(self.feature_catalog),
            notices_off: settings.chosen(keys::NOTICES_OFF).map_or_else(|| self.notices_off.clone(), |saved| words_listed(saved.as_ref())),
            librarian: self.librarian.overlaid_by(settings),
            judge_model: model(keys::MODELS_JUDGE, keys::EFFORT_JUDGE, &self.judge_model),
            proposer_model: model(keys::MODELS_PROPOSER, keys::EFFORT_PROPOSER, &self.proposer_model),
            retro_model: Model::named_at(
                &settings.chosen(keys::MODELS_RETRO).unwrap_or_else(|| self.retro_model.as_str().to_string()),
                self.retro_model.effort(),
            )
            .unwrap_or_else(|_| self.retro_model.clone()),
            standing_rules_bytes: settings
                .chosen(keys::STANDING_RULES_KIB)
                .map_or(self.standing_rules_bytes, |kib| usize::try_from(kib).unwrap_or(0) * 1024),
            prompts: self.prompts.overlaid_by(settings),
        }
    }
}

/// The words a saved list holds. **Lenient**: a value that is not a list of words reads as none, so a hand edit
/// gone wrong sends every notice rather than none.
fn words_listed(saved: Option<&store::settings_file::SettingValue>) -> Vec<String> {
    use store::settings_file::SettingValue;
    match saved {
        Some(SettingValue::List(items)) => items
            .iter()
            .filter_map(|item| match item {
                SettingValue::Text(word) => Some(word.trim().to_string()),
                _ => None,
            })
            .filter(|word| !word.is_empty())
            .collect(),
        _ => Vec::new(),
    }
}

/// An effort as the setting spells it, `None` for the harness's own.
pub fn effort_of(word: &str) -> Option<Effort> {
    match word {
        "low" => Some(Effort::Low),
        "medium" => Some(Effort::Medium),
        "high" => Some(Effort::High),
        "xhigh" => Some(Effort::XHigh),
        "max" => Some(Effort::Max),
        _ => None,
    }
}

impl crate::daemon::Fittings {
    /// The live dials as handed in, and the ones no fitting carries at what
    /// ships — `Fleet::assembled`'s, before the file is put over them.
    pub fn shipped_tuning(&self) -> Tuning {
        Tuning {
            judge_budget: self.judge_budget,
            proposer_budget: self.proposer_budget,
            budget: self.budget,
            polling: self.polling,
            noticing: self.noticing,
            run_log_retention: self.run_log_retention,
            action_authority: self.action_authority,
            workflows: true,
            workflows_off: Default::default(),
            dispute_reviews: false,
            reads_replies: true,
            quizzes: true,
            job_story: true,
            feature_catalog: true,
            notices_off: Vec::new(),
            librarian: crate::feature_library::librarian::Librarian::shipped(),
            judge_model: self.judge_model.clone(),
            proposer_model: self.proposer_model.clone(),
            retro_model: self.retro_model.clone(),
            standing_rules_bytes: verification::STANDING_RULES,
            prompts: crate::prompts::shipped(),
        }
    }
}
