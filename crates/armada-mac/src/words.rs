//! Every word the app shows, looked up by id, so any of them can be renamed without a build.
//!
//! The defaults are `words.toml` beside `Cargo.toml`, compiled in. At start the person's own file,
//! [`OVERRIDES_FILE`] in the support folder beside settings.json, is laid over them, id for id. A view calls
//! `words::get("theme.title")`; an id neither file has shows as the id itself, and is logged once.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock};

/// The person's own words, in the support folder.
pub const OVERRIDES_FILE: &str = "words.toml";

const DEFAULTS: &str = include_str!("../words.toml");

static WORDS: OnceLock<HashMap<String, &'static str>> = OnceLock::new();
static TOLD: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();

/// Lay the person's file over the defaults, once, before anything is drawn. A file that is not there is no
/// change; one that does not read is logged and left out whole.
pub fn load(overrides: Option<&Path>) {
    let mut words = defaults();
    if let Some(path) = overrides {
        match std::fs::read_to_string(path) {
            Ok(text) => match flat(&text) {
                Ok(own) => words.extend(own),
                Err(why) => crate::log::warn("the words file was not read", [("file", path.display().to_string().into()), ("why", why.into())]),
            },
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {}
            Err(why) => crate::log::warn("the words file was not read", [("file", path.display().to_string().into()), ("why", why.to_string().into())]),
        }
    }
    let _ = WORDS.set(kept(words));
}

/// The word for `id`, or the id itself where there is none.
pub fn get(id: &'static str) -> &'static str {
    let words = WORDS.get_or_init(|| kept(defaults()));
    if let Some(word) = words.get(id) {
        return word;
    }
    let told = TOLD.get_or_init(Mutex::default);
    if told.lock().is_ok_and(|mut told| told.insert(id)) {
        crate::log::warn("a word has no entry and shows as its id", [("id", id.into())]);
    }
    id
}

fn defaults() -> HashMap<String, String> {
    flat(DEFAULTS).unwrap_or_else(|why| {
        crate::log::warn("words.toml was not read", [("why", why.into())]);
        HashMap::new()
    })
}

/// A words file as ids and words: a table's key joins its parent's with a dot. Anything but a word refuses it.
fn flat(text: &str) -> Result<HashMap<String, String>, String> {
    let table: toml::Table = text.parse().map_err(|why: toml::de::Error| why.to_string())?;
    let mut words = HashMap::new();
    walk("", &table, &mut words)?;
    Ok(words)
}

fn walk(parent: &str, table: &toml::Table, words: &mut HashMap<String, String>) -> Result<(), String> {
    for (key, value) in table {
        let id = if parent.is_empty() { key.clone() } else { format!("{parent}.{key}") };
        match value {
            toml::Value::String(word) => {
                words.insert(id, word.clone());
            }
            toml::Value::Table(inner) => walk(&id, inner, words)?,
            _ => return Err(format!("{id} is not a word")),
        }
    }
    Ok(())
}

/// Kept for the life of the app, so a view holds a word as `&'static str` as it held the literal.
fn kept(words: HashMap<String, String>) -> HashMap<String, &'static str> {
    words
        .into_iter()
        .map(|(id, word)| {
            let word: &'static str = Box::leak(word.into_boxed_str());
            (id, word)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every literal id the code hands the lookup, by file.
    fn ids_in_source() -> Vec<(String, String)> {
        let mut found = Vec::new();
        let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("the source folder reads").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let text = std::fs::read_to_string(&path).expect("a source file reads");
                    for (_, rest) in text.match_indices("words::get(\"").map(|(at, call)| (at, &text[at + call.len()..])) {
                        if let Some(id) = rest.split('"').next() {
                            found.push((path.display().to_string(), id.to_string()));
                        }
                    }
                }
            }
        }
        found
    }

    #[test]
    fn every_id_the_code_names_is_in_words_toml() {
        let words = flat(DEFAULTS).expect("words.toml reads");
        let found = ids_in_source();
        assert!(found.iter().any(|(_, id)| id == "theme.title"), "the scan found the Theme section's words: {found:?}");
        let missing: Vec<String> = found.iter().filter(|(_, id)| !words.contains_key(id)).map(|(file, id)| format!("{file}: {id}")).collect();
        assert!(missing.is_empty(), "named in code, missing from words.toml: {missing:?}");
    }

    #[test]
    fn a_table_key_joins_its_parent_with_a_dot() {
        let words = flat("[theme]\ntitle = \"Look\"\ngroup.mods = \"Yours\"\n").expect("the file reads");
        assert_eq!(words.get("theme.title").map(String::as_str), Some("Look"));
        assert_eq!(words.get("theme.group.mods").map(String::as_str), Some("Yours"));
        assert!(flat("[theme]\ntitle = 3\n").is_err());
    }

    #[test]
    fn an_id_with_no_word_shows_as_itself() {
        assert_eq!(get("no.such.word"), "no.such.word");
        assert_eq!(get("theme.title"), "Theme");
    }
}
