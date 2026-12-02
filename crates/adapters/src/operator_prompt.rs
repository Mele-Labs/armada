//! What a project's hosted session is started with: his words, the Operator's rules and his own addition.
//! `docs/contracts/agent-prompt/`.

use crate::hosted_session::{operator_rules, OPERATOR_STYLE};

const PARTNER: &str = include_str!("operator_role_partner.md");
const DISPATCHER: &str = include_str!("operator_role_dispatcher.md");
const REVIEWER: &str = include_str!("operator_role_reviewer.md");

/// The rules block of a role an earlier Operator ran as, by the word its settings kept: `partner`, `dispatcher` or
/// `reviewer`. **No start reads it**: it stays for the export of his old per-project settings.
pub fn role_rules(role: &str) -> Option<&'static str> {
    match role {
        "partner" => Some(PARTNER),
        "dispatcher" => Some(DISPATCHER),
        "reviewer" => Some(REVIEWER),
        _ => None,
    }
}

/// What one project's session is started with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperatorPrompt {
    /// His words about what it is for, first in the prompt. Empty where he has none.
    pub words: String,
    /// His own addition, last in the prompt, after the rules. Empty where he has none.
    pub extra: String,
    /// The output style it runs in.
    pub style: String,
}

impl Default for OperatorPrompt {
    fn default() -> OperatorPrompt {
        OperatorPrompt { words: String::new(), extra: String::new(), style: OPERATOR_STYLE.to_string() }
    }
}

impl OperatorPrompt {
    /// The system prompt, in order: his words, the Operator's rules, his addition. A part that is empty is left out.
    pub fn told(&self) -> String {
        let rules = operator_rules();
        [self.words.trim(), rules.trim(), self.extra.trim()]
            .into_iter()
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("\n\n")
    }
}
