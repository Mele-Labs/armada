//! The prompts a person may override in settings.json, as Fleet ships them and
//! as they stand.
//!
//! **The wording stays where it always lived**, beside the code that builds the
//! prompt and the tests that hold it to `docs/contracts/agent-prompt.md`; this
//! module only gathers it, hands it to the table as each key's default, and
//! answers what is in force. [`Prompts`] rides [`crate::tuning::Tuning`], so a
//! save reaches the next prompt built and never one already sent.
//!
//! **A template's placeholders are filled in one pass**: what fills one is
//! never read again for another, so a request or a record that happens to
//! spell `{record}` reaches the model as written.

use std::sync::LazyLock;

use config::settings::{self as keys, Supplied, Words};

/// The table itself, and its filling, live below Fleet so a subsystem crate builds from the same words.
pub use fleet_context::prompts::{fill, Prompts};


internal! {
mod judge;
}

/// Every prompt as it ships, read from the module that owns its wording.
fn shipped_texts() -> Vec<(Words, String)> {
    vec![
        (keys::PROMPT_SCOUT_ASK, crate::scout::shipped_ask()),
        (keys::PROMPT_SCOUT_READ_IN, crate::scout::shipped_read_in()),
        (keys::PROMPT_SCOUT_RESCUE, crate::scout::shipped_rescue()),
        (
            keys::PROMPT_RETRO_SESSION,
            crate::retro::SESSION_QUESTION.to_string(),
        ),
        (
            keys::PROMPT_RETRO_WHERE_FIXES_LAND,
            crate::retro::LANDS_IN.to_string(),
        ),
        (
            keys::PROMPT_RETRO_HOW_TO_WRITE,
            crate::retro::TEXTS.to_string(),
        ),
        (keys::PROMPT_RETRO_REVIEW, crate::retro::REVIEW.to_string()),
        (keys::PROMPT_RETRO_ASK, crate::retro::ASK.to_string()),
        (keys::PROMPT_LOGBOOK_DISTIL, crate::logbook::QUESTION.to_string()),
        (keys::PROMPT_TEACHING_READ, crate::teaching::QUESTION.to_string()),
        (
            keys::PROMPT_AUTOPILOT_SENTENCE,
            crate::autopilot::sentence::QUESTION.to_string(),
        ),
        (
            keys::PROMPT_AUTOPILOT_PICKER,
            crate::autopilot::picking::QUESTION.to_string(),
        ),
        (
            keys::PROMPT_AUTOPILOT_DECIDER,
            crate::autopilot::deciding::QUESTION.to_string(),
        ),
        (
            keys::PROMPT_TEST_MAP_READING,
            crate::test_map_reading::QUESTION.to_string(),
        ),
        (
            keys::PROMPT_WORKFLOW_CHANGE,
            crate::workflow_changes::QUESTION.to_string(),
        ),
    ]
    .into_iter()
    .chain(crate::repair::shipped_texts())
    .chain(
        judge::judge()
            .into_iter()
            .map(|(key, piece)| (key, piece.shipped.to_string())),
    )
    .collect()
}

/// `supplied` with every prompt's shipped text as its key's default, which is
/// what Bridge shows and what "Reset to shipped" puts back.
pub fn supplied(supplied: Supplied) -> Supplied {
    shipped_texts()
        .into_iter()
        .fold(supplied, |supplied, (key, text)| supplied.words(key, text))
}

static SHIPPED: LazyLock<Prompts> = LazyLock::new(|| Prompts::of(shipped_texts()));

/// Every prompt as Armada ships it.
pub fn shipped() -> Prompts {
    SHIPPED.clone()
}

/// The Judge's pieces as `prompts` word them, for `verification` to lay its
/// briefs in. That crate knows no settings; Fleet owns the override.
pub fn wording(prompts: &Prompts) -> verification::Wording {
    judge::judge()
        .into_iter()
        .fold(verification::Wording::shipped(), |wording, (key, piece)| {
            wording.with(piece, prompts.get(key))
        })
}
