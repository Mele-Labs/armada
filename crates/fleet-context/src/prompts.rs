//! The words of every prompt a person may override, as they stand at one instant.
//!
//! **What ships is gathered in `fleet`**, from the module that owns each prompt's wording; this
//! holds the table and fills it, so a subsystem in a crate of its own builds its prompt from the
//! same words Fleet has in force.
//!
//! **A template's placeholders are filled in one pass**: what fills one is never read again for
//! another, so a request or a record that happens to spell `{record}` reaches the model as written.

use std::collections::BTreeMap;
use std::sync::Arc;

use config::settings::{self as keys, Key, Resolved, Words};

/// The words of every overridable prompt at one instant. Cheap to clone, so a
/// prompt being built holds the words it started with.
#[derive(Clone, Debug)]
pub struct Prompts(Arc<BTreeMap<&'static str, String>>);

impl Prompts {
    /// The prompts named by `texts`, each key's words as given.
    pub fn of(texts: impl IntoIterator<Item = (Words, String)>) -> Prompts {
        Prompts(Arc::new(texts.into_iter().map(|(key, text)| (key.name(), text)).collect()))
    }

    /// These prompts with every one the file holds put over them. The table
    /// has already refused a saved prompt that drops a placeholder.
    pub fn overlaid_by(&self, settings: &Resolved) -> Prompts {
        let mut words = (*self.0).clone();
        for key in keys::prompt_keys() {
            if let Some(chosen) = settings.chosen(key) {
                words.insert(key.name(), chosen);
            }
        }
        Prompts(Arc::new(words))
    }

    /// The words of `key` in force.
    pub fn get(&self, key: Words) -> &str {
        self.0.get(key.name()).map_or("", String::as_str)
    }

    /// The words of `key` with its placeholders filled. See [`fill`].
    pub fn fill(&self, key: Words, values: &[(&str, &str)]) -> String {
        fill(self.get(key), values)
    }
}

/// `template` with each `{name}` in `values` replaced by its value, in one
/// pass. `verification::fill`, the one implementation of it.
pub fn fill(template: &str, values: &[(&str, &str)]) -> String {
    verification::fill(template, values)
}
