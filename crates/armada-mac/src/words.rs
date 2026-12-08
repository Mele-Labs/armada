//! Every word the app shows, looked up by id, so any of them can be renamed without a build.
//!
//! The defaults are `words.toml` beside `Cargo.toml`, compiled in. At start the person's own file,
//! [`OVERRIDES_FILE`] in the support folder beside settings.json, is laid over them, id for id. A view calls
//! `words::get("theme.title")`; an id neither file has shows as the id itself, and is logged once. Customise
//! renames a word by laying a new file over the defaults ([`set_overrides`]); the next frame draws it.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::sync::{Mutex, OnceLock, RwLock};

/// The person's own words, in the support folder.
pub const OVERRIDES_FILE: &str = "words.toml";

const DEFAULTS: &str = include_str!("../words.toml");

static WORDS: OnceLock<RwLock<HashMap<String, &'static str>>> = OnceLock::new();
static TOLD: OnceLock<Mutex<HashSet<&'static str>>> = OnceLock::new();

/// Lay the person's file over the defaults before anything is drawn, and say what it held. A file that is not
/// there is no change; one that does not read is logged and left out whole.
pub fn load(overrides: Option<&Path>) -> BTreeMap<String, String> {
    let own = overrides.map(read_overrides).unwrap_or_default();
    set_overrides(&own);
    own
}

/// The person's words file, as ids and words. Nothing where it is not there or does not read.
pub fn read_overrides(path: &Path) -> BTreeMap<String, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => match flat(&text) {
            Ok(own) => own.into_iter().collect(),
            Err(why) => {
                crate::log::warn("the words file was not read", [("file", path.display().to_string().into()), ("why", why.into())]);
                BTreeMap::new()
            }
        },
        Err(why) if why.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
        Err(why) => {
            crate::log::warn("the words file was not read", [("file", path.display().to_string().into()), ("why", why.to_string().into())]);
            BTreeMap::new()
        }
    }
}

/// A words file's text as ids and words, or why it does not read, with its line.
pub fn parse_overrides(text: &str) -> Result<BTreeMap<String, String>, String> {
    flat(text).map(|own| own.into_iter().collect())
}

/// The words file `own` makes: one `"id" = "word"` line each, which [`read_overrides`] reads back.
pub fn overrides_text(own: &BTreeMap<String, String>) -> Result<String, String> {
    toml::to_string(own).map_err(|why| why.to_string())
}

/// Put `own` over the defaults from now on: what Customise renamed, or an undo of it. The next frame draws it.
pub fn set_overrides(own: &BTreeMap<String, String>) {
    let mut words = defaults();
    words.extend(own.iter().map(|(id, word)| (id.clone(), word.clone())));
    let words = kept(words);
    let table = WORDS.get_or_init(|| RwLock::new(HashMap::new()));
    if let Ok(mut held) = table.write() {
        *held = words;
    }
}

/// The word `words.toml` ships for `id`, which Reset goes back to.
pub fn shipped(id: &str) -> Option<String> {
    defaults().remove(id)
}

/// The word for `id`, or the id itself where there is none.
pub fn get(id: &'static str) -> &'static str {
    let table = WORDS.get_or_init(|| RwLock::new(kept(defaults())));
    if let Some(word) = table.read().ok().and_then(|words| words.get(id).copied()) {
        return word;
    }
    let told = TOLD.get_or_init(Mutex::default);
    if told.lock().is_ok_and(|mut told| told.insert(id)) {
        crate::log::warn("a word has no entry and shows as its id", [("id", id.into())]);
    }
    id
}

/// The word for an id made at run time, such as a field's by its name in blocks.json. None where there is none.
pub fn find(id: &str) -> Option<&'static str> {
    let table = WORDS.get_or_init(|| RwLock::new(kept(defaults())));
    table.read().ok().and_then(|words| words.get(id).copied())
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

/// Kept for the life of the app, so a view holds a word as `&'static str` as it held the literal. A rename
/// leaks its words once more: a handful of bytes per press, which a spike can carry.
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
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let mut folders = [root.join("src"), root.join("home/src")].to_vec();
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).expect("the source folder reads").flatten() {
                let path = entry.path();
                if path.is_dir() {
                    folders.push(path);
                } else if path.extension().is_some_and(|ext| ext == "rs") {
                    let text = std::fs::read_to_string(&path).expect("a source file reads");
                    for lookup in ["words::get(\"", "self.word(\""] {
                        for (at, call) in text.match_indices(lookup) {
                            if let Some(id) = text[at + call.len()..].split('"').next() {
                                found.push((path.display().to_string(), id.to_string()));
                            }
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
    fn a_renamed_word_reads_back_from_its_file() {
        let own: BTreeMap<String, String> = [("theme.title".to_string(), "Looks".to_string())].into();
        let text = overrides_text(&own).expect("the file is written");
        let read: BTreeMap<String, String> = flat(&text).expect("the file reads").into_iter().collect();
        assert_eq!(read, own);
        assert_eq!(shipped("theme.title").as_deref(), Some("Theme"));
    }

    #[test]
    fn an_id_with_no_word_shows_as_itself() {
        assert_eq!(get("no.such.word"), "no.such.word");
        assert_eq!(get("theme.title"), "Theme");
    }
}
