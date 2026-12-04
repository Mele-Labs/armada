//! Where a review tool comes from, and which ones a repository has.
//! `docs/concepts/pull-review.md`, *Review tools*.
//!
//! **Three places, merged by id, a person's own winning**: the set Armada carries, then the
//! repository's own `.armada/review-tools/`, then Kit's `~/.armada/review-tools/`. The rule is
//! [`crate::Catalogue`]'s for workflows, and so is the other half of it: **a file that does not fit
//! is left out and named, wherever it came from**, and the others stand.
//!
//! A definition is one file, `<id>.md`: front matter naming `kind` (`tool` or `explanation`),
//! `name` and, optionally, the `model` it runs on, the `effort` it thinks at and the `harness` it runs
//! under, then the prompt. **The id is the name lower cased with its words joined by a dash**, so
//! two places define the same thing by naming it the same. What shape an answer takes is not a
//! definition's to say: it is Fleet's, by kind and id.
//!
//! **Text in, not directories**, so a test drives it with no file.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde_yaml_ng::Value;

use crate::error::{LoadError, Refusal};
use crate::yaml::{self, Table};

/// Where a carried definition says it was read from. Bracketed so it cannot be mistaken for a path.
pub const CARRIED_AT: &str = "<carried by Armada>";

/// The set Armada carries, in the order Bridge draws it.
const CARRIED: [(&str, &str); 10] = [
    ("risks.md", include_str!("../review-tools/risks.md")),
    ("bugs.md", include_str!("../review-tools/bugs.md")),
    (
        "api-breaking-changes.md",
        include_str!("../review-tools/api-breaking-changes.md"),
    ),
    ("how-it-works.md", include_str!("../review-tools/how-it-works.md")),
    ("user-impact.md", include_str!("../review-tools/user-impact.md")),
    ("how-to-test.md", include_str!("../review-tools/how-to-test.md")),
    ("why.md", include_str!("../review-tools/why.md")),
    ("walk.md", include_str!("../review-tools/walk.md")),
    ("tour.md", include_str!("../review-tools/tour.md")),
    ("what-changed.md", include_str!("../review-tools/what-changed.md")),
];

const KEYS: &[&str] = &["kind", "name", "model", "effort", "harness"];
/// The efforts a file may name. Absent is the review model's own.
const EFFORTS: &[(&str, &str)] = &[("low", "low"), ("medium", "medium"), ("high", "high"), ("xhigh", "xhigh"), ("max", "max")];
const EFFORT_WORDS: &[&str] = &["low", "medium", "high", "xhigh", "max"];
const KINDS: &[(&str, ToolKind)] = &[("tool", ToolKind::Tool), ("explanation", ToolKind::Explanation)];
const KIND_WORDS: &[&str] = &["tool", "explanation"];

/// The most characters a name or a prompt may have. A prompt is read by a model on every run, so a
/// file that is a book is a mistake worth naming.
const NAME_AT_MOST: usize = 80;
const PROMPT_AT_MOST: usize = 20_000;

/// Where a definition was read from.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ToolSource {
    Armada,
    Kit,
    Repository,
}

impl ToolSource {
    pub fn as_wire(self) -> &'static str {
        match self {
            ToolSource::Armada => "armada",
            ToolSource::Kit => "kit",
            ToolSource::Repository => "repository",
        }
    }

    fn possessive(self) -> &'static str {
        match self {
            ToolSource::Armada => "Armada's",
            ToolSource::Kit => "Kit's",
            ToolSource::Repository => "the repository's",
        }
    }
}

/// What a definition is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolKind {
    Tool,
    Explanation,
}

impl ToolKind {
    pub fn as_wire(self) -> &'static str {
        match self {
            ToolKind::Tool => "tool",
            ToolKind::Explanation => "explanation",
        }
    }
}

/// One definition, as text, and the place it was read from. **No public way to say a definition is
/// Armada's**: [`carried`] is the only source of those.
#[derive(Debug, Clone)]
pub struct Written {
    source: ToolSource,
    path: PathBuf,
    text: String,
}

impl Written {
    pub fn in_kit(path: PathBuf, text: String) -> Written {
        Written {
            source: ToolSource::Kit,
            path,
            text,
        }
    }

    pub fn in_repository(path: PathBuf, text: String) -> Written {
        Written {
            source: ToolSource::Repository,
            path,
            text,
        }
    }
}

/// Every definition Armada carries.
pub fn carried() -> Vec<Written> {
    CARRIED
        .iter()
        .map(|(file, text)| Written {
            source: ToolSource::Armada,
            path: Path::new(CARRIED_AT).join(file),
            text: (*text).to_string(),
        })
        .collect()
}

/// One definition that fit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Def {
    pub id: String,
    pub kind: ToolKind,
    pub name: String,
    pub prompt: String,
    /// The model its front matter names. Absent runs it on the project's review model.
    pub model: Option<String>,
    /// The effort its front matter names: one of `low`, `medium`, `high`, `xhigh`, `max`. Absent is the model's own.
    pub effort: Option<String>,
    /// The harness its front matter names, in the harness's own name. Absent is the one Fleet runs.
    pub harness: Option<String>,
    pub source: ToolSource,
    /// The place a definition of the same id was replaced from, where this one replaced one.
    pub replaces: Option<ToolSource>,
    /// The repository, where this is Kit's and hides a repository definition of the same id that
    /// says something else. **Two copies that are the same hide nothing.**
    pub hides: Option<ToolSource>,
}

/// A file that did not fit, and the reason in a sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftOut {
    pub path: PathBuf,
    pub source: ToolSource,
    pub said: String,
}

/// What the three places come to.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Resolved {
    /// Armada's first, in the order it carries them; a later place keeps the position of the
    /// definition it replaced, and a name nobody had is added at the end.
    pub defs: Vec<Def>,
    pub left_out: Vec<LeftOut>,
}

impl Resolved {
    pub fn get(&self, id: &str) -> Option<&Def> {
        self.defs.iter().find(|one| one.id == id)
    }
}

/// A name as the file that holds it is called: lower case, words joined by a dash.
pub fn id_of(name: &str) -> String {
    let mut id = String::new();
    let mut gap = false;
    for letter in name.trim().chars() {
        if letter.is_ascii_alphanumeric() {
            if gap && !id.is_empty() {
                id.push('-');
            }
            gap = false;
            id.push(letter.to_ascii_lowercase());
        } else {
            gap = true;
        }
    }
    id
}

/// What a definition runs as, each absent for the review model's own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Tuning<'a> {
    pub model: Option<&'a str>,
    pub effort: Option<&'a str>,
    pub harness: Option<&'a str>,
}

/// The text of a definition's file: what a save writes. A blank `model`, `effort` or `harness` writes none.
pub fn file_of(kind: ToolKind, name: &str, tuning: Tuning<'_>, prompt: &str) -> String {
    let quote = |text: &str| {
        serde_yaml_ng::to_string(text)
            .map(|quoted| quoted.trim_end().to_string())
            .unwrap_or_else(|_| format!("\"{text}\""))
    };
    let line = |key: &str, value: Option<&str>| {
        value
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| format!("{key}: {}\n", quote(value)))
            .unwrap_or_default()
    };
    let tuned = [("model", tuning.model), ("effort", tuning.effort), ("harness", tuning.harness)]
        .into_iter()
        .map(|(key, value)| line(key, value))
        .collect::<String>();
    format!(
        "---\nkind: {}\nname: {}\n{tuned}---\n{}\n",
        kind.as_wire(),
        quote(name),
        prompt.trim()
    )
}

/// The reasons a definition would not be kept, before anything is written: the checks a file is
/// held to. `Ok` is the id the file would be found by.
pub fn fit(kind: ToolKind, name: &str, tuning: Tuning<'_>, prompt: &str) -> Result<String, String> {
    let path = Path::new("review-tool.md");
    parse(path, &file_of(kind, name, tuning, prompt)).map(|(_, _, id, _, _)| id)
}

/// A definition's model, effort and harness, as its file names them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Tuned {
    model: Option<String>,
    effort: Option<String>,
    harness: Option<String>,
}

/// Kind, name, id, prompt, and what it runs as.
type Parsed = (ToolKind, String, String, String, Tuned);

/// Split a file into its front matter and what follows. Shared with `judge_types`, whose files open the
/// same way.
pub(crate) fn split_front<'a>(text: &'a str, holding: &str) -> Result<(String, &'a str), String> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut lines = text.split_inclusive('\n');
    let opening = lines.next().unwrap_or("");
    if opening.trim_end() != "---" {
        return Err(format!("it does not open with a `---` line holding {holding}"));
    }
    let (mut front, mut used, mut closed) = (String::new(), opening.len(), false);
    for line in lines {
        used += line.len();
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        front.push_str(line);
    }
    if !closed {
        return Err("its front matter has no closing `---` line".to_string());
    }
    Ok((front, &text[used..]))
}

/// The checks a name and a prompt are held to, wherever the file is for. `Ok` is the trimmed name, the id
/// it makes and the trimmed prompt. Shared with `judge_types`.
pub(crate) fn named_and_worded(name: &str, prompt: &str) -> Result<(String, String, String), String> {
    let name = name.trim().to_string();
    let id = id_of(&name);
    if id.is_empty() {
        return Err(format!("`{name}` has no letters or digits, so it makes no id"));
    }
    if name.chars().count() > NAME_AT_MOST {
        return Err(format!("its name is longer than {NAME_AT_MOST} characters"));
    }
    let prompt = prompt.trim().to_string();
    if prompt.is_empty() {
        return Err("it has no prompt after its front matter".to_string());
    }
    if prompt.chars().count() > PROMPT_AT_MOST {
        return Err(format!("its prompt is longer than {PROMPT_AT_MOST} characters"));
    }
    Ok((name, id, prompt))
}

/// Parse one file. Every fault of its front matter is reported, not the first.
fn parse(path: &Path, text: &str) -> Result<Parsed, String> {
    let (front, prompt) = split_front(text, "its kind and name")?;
    let front = front.as_str();
    let root: Value = serde_yaml_ng::from_str(front).map_err(|cause| {
        LoadError::NotYaml {
            path: path.to_path_buf(),
            cause,
        }
        .to_string()
    })?;
    let mut out: Vec<Refusal> = Vec::new();
    let mut table = Table::open("", &root, &mut out);
    let (kind, name, model, effort, harness) = match table.as_mut() {
        Some(table) => (
            table
                .required("kind", &mut out)
                .and_then(|v| yaml::word("kind", v, KINDS, KIND_WORDS, KIND_WORDS, &mut out)),
            table
                .required("name", &mut out)
                .and_then(|v| yaml::text("name", v, &mut out)),
            table
                .optional("model")
                .and_then(|v| yaml::text("model", v, &mut out)),
            table
                .optional("effort")
                .and_then(|v| yaml::word("effort", v, EFFORTS, EFFORT_WORDS, EFFORT_WORDS, &mut out)),
            table
                .optional("harness")
                .and_then(|v| yaml::text("harness", v, &mut out))
                .and_then(|harness| one_word(&harness, &mut out)),
        ),
        None => (None, None, None, None, None),
    };
    if let Some(table) = table {
        table.close(KEYS, &mut out);
    }
    if !out.is_empty() {
        return Err(LoadError::Refused {
            path: path.to_path_buf(),
            refusals: out,
        }
        .to_string());
    }
    let (Some(kind), Some(name)) = (kind, name) else {
        return Err("it names no kind or no name".to_string());
    };
    let (name, id, prompt) = named_and_worded(&name, prompt)?;
    let tuned = Tuned {
        model: model.map(|model| model.trim().to_string()),
        effort: effort.map(str::to_string),
        harness,
    };
    Ok((kind, name, id, prompt, tuned))
}

/// A harness is named by one word, as the harness names itself.
fn one_word(harness: &str, out: &mut Vec<Refusal>) -> Option<String> {
    let harness = harness.trim();
    if harness.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_') {
        return Some(harness.to_string());
    }
    out.push(Refusal::new(
        "harness",
        crate::error::Fault::WrongType {
            wanted: "one word, the harness's own name",
            found: "words",
        },
    ));
    None
}

/// Merge the definitions in hand. **The order they arrive in decides nothing** and the source decides
/// everything. Two files in one place sharing an id are a fault in that place: both are left out.
pub fn resolve(written: impl IntoIterator<Item = Written>) -> Resolved {
    let mut left_out = Vec::new();
    let mut placed: BTreeMap<(ToolSource, String), Vec<(Parsed, PathBuf)>> = BTreeMap::new();
    let mut order: Vec<(ToolSource, String)> = Vec::new();
    for one in written {
        match parse(&one.path, &one.text) {
            Ok(parsed) => {
                let key = (one.source, parsed.2.clone());
                if !placed.contains_key(&key) {
                    order.push(key.clone());
                }
                placed.entry(key).or_default().push((parsed, one.path));
            }
            Err(said) => left_out.push(LeftOut {
                path: one.path.clone(),
                source: one.source,
                said: format!("{} was left out, because {said}", one.path.display()),
            }),
        }
    }
    let mut defs: Vec<Def> = Vec::new();
    // Armada's, then the repository's, then Kit's; inside a place, the order the files arrived in.
    for place in [ToolSource::Armada, ToolSource::Repository, ToolSource::Kit] {
        for key in order.iter().filter(|(source, _)| *source == place) {
            let Some(mut files) = placed.remove(key) else { continue };
            if files.len() > 1 {
                let paths: Vec<String> = files.iter().map(|(_, path)| path.display().to_string()).collect();
                for (_, path) in &files {
                    left_out.push(LeftOut {
                        path: path.clone(),
                        source: place,
                        said: format!(
                            "{} was left out, because {} define `{}` in {} place: {}",
                            path.display(),
                            files.len(),
                            key.1,
                            place.possessive(),
                            paths.join(", ")
                        ),
                    });
                }
                continue;
            }
            let ((kind, name, id, prompt, tuned), _) = files.remove(0);
            let def = Def {
                id: id.clone(),
                kind,
                name,
                prompt,
                model: tuned.model,
                effort: tuned.effort,
                harness: tuned.harness,
                source: place,
                replaces: None,
                hides: None,
            };
            match defs.iter().position(|held| held.id == id) {
                Some(at) => {
                    let replaced = &defs[at];
                    let differs = (replaced.kind, &replaced.name, &replaced.prompt, &replaced.model, &replaced.effort, &replaced.harness)
                        != (def.kind, &def.name, &def.prompt, &def.model, &def.effort, &def.harness);
                    let hides = (place == ToolSource::Kit && replaced.source == ToolSource::Repository && differs)
                        .then_some(ToolSource::Repository);
                    defs[at] = Def {
                        replaces: Some(replaced.source),
                        hides,
                        ..def
                    };
                }
                None => defs.push(def),
            }
        }
    }
    Resolved { defs, left_out }
}
