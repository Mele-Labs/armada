//! A block document checked as JSON before serde reads it, so each problem names its exact place, such as
//! `blocks[4].rows[2]`, and a field the format has no name for is heard of, where serde would drop it.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use super::{BlockDocument, MOST_BLOCKS, MOST_COLUMNS, MOST_DOCUMENT_BYTES, MOST_ID_CHARS, MOST_TABLE_ROWS, RESERVED_IDS};

/// Most problems one refusal says. The rest are counted.
const MOST_PROBLEMS_SAID: usize = 12;
/// Most levels blocks nest, a top-level block being the first.
pub const MOST_DEPTH: usize = 4;
/// Most rows of a grid one block takes.
pub const MOST_ROW_SPAN: u64 = 6;
/// Most lines a revision's `changes` holds, and most characters in one.
pub const MOST_CHANGES: usize = 12;
pub const MOST_CHANGE_CHARS: usize = 200;

const TOP_FIELDS: [&str; 5] = ["title", "kind", "theme", "changes", "blocks"];
const THEME_FIELDS: [&str; 8] = ["mode", "neutrals", "accent", "display", "body", "density", "radius", "dividers"];
const COMMON_FIELDS: [&str; 6] = ["id", "type", "span", "row_span", "surface", "tone"];
const TYPES: [&str; 15] = ["prose", "heading", "list", "markdown", "callout", "quote", "code", "table", "chart", "takes", "pr", "job", "plugin", "grid", "stack"];
/// Most bytes a plugin block's `ref` weighs, written as JSON: the arguments of one tool call.
pub const MOST_REF_BYTES: usize = 4 * 1024;
const SURFACES: [&str; 4] = ["flat", "card", "sunken", "tint"];
const TONES: [&str; 6] = ["neutral", "accent", "info", "success", "caution", "danger"];
const GAPS: [&str; 3] = ["sm", "md", "lg"];
const MODES: [&str; 4] = ["app", "system", "dark", "light"];
const FAMILIES: [&str; 3] = ["sans", "serif", "mono"];
const DENSITIES: [&str; 3] = ["airy", "regular", "compact"];
const RADII: [&str; 4] = ["none", "sm", "md", "lg"];
const DIVIDERS: [&str; 2] = ["hairline", "none"];

/// Every reason a document is not kept, each naming its place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DocumentProblems(pub Vec<String>);

impl DocumentProblems {
    pub(crate) fn one(problem: impl Into<String>) -> Self {
        DocumentProblems(vec![problem.into()])
    }

    /// The refusal a Job reads: at most twelve problems, and a count of the rest.
    pub fn refusal(&self) -> String {
        let said: Vec<&str> = self.0.iter().take(MOST_PROBLEMS_SAID).map(String::as_str).collect();
        let more = match self.0.len().saturating_sub(MOST_PROBLEMS_SAID) {
            0 => String::new(),
            left => format!("; and {left} more"),
        };
        format!("the document was not kept: {}{more}. Fix these and call write_document again", said.join("; "))
    }
}

impl std::fmt::Display for DocumentProblems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.refusal())
    }
}

impl std::error::Error for DocumentProblems {}

/// Read a block document an agent wrote, or a revision Fleet kept: every rule checked on the raw JSON, then each
/// block without an id given one, `b1`, `b2` and on, skipping ids in use, in document order.
pub fn read_document(mut value: Value) -> Result<BlockDocument, DocumentProblems> {
    let weight = crate::encode(&value).map(|text| text.len()).unwrap_or(usize::MAX);
    if weight > MOST_DOCUMENT_BYTES {
        return Err(DocumentProblems::one(format!(
            "the document is {weight} bytes and holds at most {MOST_DOCUMENT_BYTES}. Split it into two documents"
        )));
    }
    let shape = kind_of(&value);
    let Some(fields) = value.as_object_mut() else {
        return Err(DocumentProblems::one(format!("the document is {shape}. It must be an object with `title`, `kind` and `blocks`")));
    };
    let mut walk = Walk::default();
    walk.unknown(fields, &TOP_FIELDS, "the document");
    walk.text(fields.get("title"), "title", true, true);
    walk.text(fields.get("kind"), "kind", true, true);
    if let Some(theme) = fields.get("theme") {
        walk.theme(theme);
    }
    if let Some(changes) = fields.get("changes") {
        walk.changes(changes);
    }
    match fields.get_mut("blocks") {
        Some(Value::Array(blocks)) => walk.blocks(blocks, "blocks", 1, None),
        Some(other) => walk.problems.push(format!("`blocks` is {}. It must be a list of blocks", kind_of(other))),
        None => walk.problems.push(String::from("the document has no `blocks`. Send it as a list, empty where there is none")),
    }
    if walk.count > MOST_BLOCKS {
        walk.problems.push(format!("the document holds {} blocks and holds at most {MOST_BLOCKS}. Split it into two documents", walk.count));
    }
    if !walk.problems.is_empty() {
        return Err(DocumentProblems(walk.problems));
    }
    let mut taken: BTreeSet<String> = walk.ids.into_keys().collect();
    let mut next = 0;
    if let Some(Value::Array(blocks)) = value.get_mut("blocks") {
        ids_given(blocks, &mut taken, &mut next);
    }
    serde_json::from_value(value).map_err(|why| DocumentProblems::one(format!("the document does not read: {why}")))
}

/// Each block without an id given the first free `b<n>`, a layout block before what it holds.
fn ids_given(blocks: &mut [Value], taken: &mut BTreeSet<String>, next: &mut usize) {
    for block in blocks {
        let Value::Object(fields) = block else { continue };
        if !fields.contains_key("id") {
            let id = loop {
                *next += 1;
                let id = format!("b{next}");
                if !taken.contains(&id) {
                    break id;
                }
            };
            taken.insert(id.clone());
            fields.insert(String::from("id"), Value::String(id));
        }
        if let Some(Value::Array(inner)) = fields.get_mut("blocks") {
            ids_given(inner, taken, next);
        }
    }
}

/// Whether `id` is one a block or a take may hold: 1 to 40 lower case letters, digits and dashes, not dashes alone.
pub fn id_shaped(id: &str) -> bool {
    !id.is_empty()
        && id.chars().count() <= MOST_ID_CHARS
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        && id.chars().any(|c| c != '-')
}

#[derive(Default)]
struct Walk {
    problems: Vec<String>,
    /// Every block id, with the place that holds it first.
    ids: BTreeMap<String, String>,
    count: usize,
}

impl Walk {
    fn blocks(&mut self, blocks: &mut [Value], list: &str, depth: usize, grid: Option<u64>) {
        for (at, block) in blocks.iter_mut().enumerate() {
            self.block(block, &format!("{list}[{at}]"), depth, grid);
        }
    }

    /// One block at `here`, `depth` levels down, `grid` the columns of the grid that holds it where one does.
    fn block(&mut self, block: &mut Value, here: &str, depth: usize, grid: Option<u64>) {
        self.count += 1;
        if depth > MOST_DEPTH {
            self.problems.push(format!("`{here}` is nested {depth} deep, and blocks nest at most {MOST_DEPTH}"));
            return;
        }
        let Value::Object(fields) = block else {
            self.problems.push(format!("`{here}` is {}. A block is an object with a `type`", kind_of(block)));
            return;
        };
        let kind = match fields.get("type") {
            Some(Value::String(kind)) if TYPES.contains(&kind.as_str()) => kind.clone(),
            None => {
                self.problems.push(format!("`{here}` has no `type`. Types: {}", TYPES.join(", ")));
                return;
            }
            other => {
                self.problems.push(format!("`{here}.type` is {}. Types: {}", seen(other), TYPES.join(", ")));
                return;
            }
        };
        let own = own_fields(&kind);
        let allowed: Vec<&str> = COMMON_FIELDS.iter().chain(own.iter()).copied().collect();
        self.unknown(fields, &allowed, &format!("`{here}`, a {kind} block,"));
        self.id(fields.get("id"), here);
        self.placed(fields, here, grid);
        self.one_of(fields.get("surface"), &format!("{here}.surface"), &SURFACES);
        self.one_of(fields.get("tone"), &format!("{here}.tone"), &TONES);
        match kind.as_str() {
            "prose" => {
                self.text(fields.get("text"), &format!("{here}.text"), true, false);
                self.one_of(fields.get("size"), &format!("{here}.size"), &["lead", "body", "small"]);
            }
            "heading" => {
                self.text(fields.get("text"), &format!("{here}.text"), true, false);
                self.whole(fields.get("level"), &format!("{here}.level"), 1, 4, "a heading's level is 1 to 4");
            }
            "list" => self.list(fields, here),
            "markdown" => self.text(fields.get("text"), &format!("{here}.text"), true, true),
            "callout" | "quote" | "code" => {
                self.text(fields.get("text"), &format!("{here}.text"), true, false);
                for optional in ["title", "cite", "lang"].iter().filter(|name| own.contains(*name)) {
                    self.text(fields.get(*optional), &format!("{here}.{optional}"), false, false);
                }
                if let Some(run) = fields.get("run").filter(|one| !one.is_boolean()) {
                    self.problems.push(format!("`{here}.run` is {}. It must be true or false", seen(Some(run))));
                }
            }
            "table" => self.table(fields, here),
            "chart" => self.chart(fields, here),
            "takes" => self.takes(fields, here),
            "pr" | "job" => self.card(fields, here, &kind),
            "plugin" => self.plugin(fields, here),
            _ => self.layout(fields, here, depth, &kind),
        }
    }

    fn id(&mut self, id: Option<&Value>, here: &str) {
        self.id_at(id, &format!("{here}.id"), here);
    }

    /// An id at `place`, a block's or a table row's, kept as held by `holder`.
    fn id_at(&mut self, id: Option<&Value>, place: &str, holder: &str) {
        let id = match id {
            None => return,
            Some(Value::String(id)) => id,
            other => {
                self.problems.push(format!("`{place}` is {}. It must be a string", seen(other)));
                return;
            }
        };
        if !id_shaped(id) {
            self.problems.push(format!(
                "`{place}` is {}. An id is 1 to {MOST_ID_CHARS} lower case letters, digits and dashes",
                seen(Some(&Value::String(id.clone())))
            ));
        } else if RESERVED_IDS.contains(&id.as_str()) {
            self.problems.push(format!("`{place}` `{id}` names a field of the document. Pick another"));
        } else if let Some(first) = self.ids.get(id) {
            self.problems.push(format!("`{place}` `{id}` is taken by `{first}`. Ids are unique in the document"));
        } else {
            self.ids.insert(id.clone(), holder.to_string());
        }
    }

    /// `span` and `row_span`, which only a grid's own blocks take.
    fn placed(&mut self, fields: &Map<String, Value>, here: &str, grid: Option<u64>) {
        for name in ["span", "row_span"] {
            if fields.contains_key(name) && grid.is_none() {
                self.problems.push(format!("`{here}.{name}` is read only on a grid's own blocks. Leave it out, or put the block in a grid"));
            }
        }
        let Some(cols) = grid else { return };
        if let Some(span) = fields.get("span") {
            match span.as_u64() {
                Some(span) if (1..=cols).contains(&span) => {}
                Some(span) => self.problems.push(format!("`{here}.span` is {span}, and its grid has {cols} columns")),
                None => self.problems.push(format!("`{here}.span` is {}. It must be a whole number from 1 to {cols}", seen(Some(span)))),
            }
        }
        self.whole(fields.get("row_span"), &format!("{here}.row_span"), 1, MOST_ROW_SPAN, "a block takes 1 to 6 rows of a grid");
    }

    /// A list: at least one item, each a string.
    fn list(&mut self, fields: &Map<String, Value>, here: &str) {
        match fields.get("items") {
            Some(Value::Array(items)) if !items.is_empty() => {
                for at in 0..items.len() {
                    self.text(items.get(at), &format!("{here}.items[{at}]"), true, false);
                }
            }
            Some(Value::Array(_)) => self.problems.push(format!("`{here}.items` is empty, and a list has at least one item")),
            other => self.problems.push(format!("`{here}.items` is {}. It must be a list of strings", seen(other))),
        }
        if let Some(ordered) = fields.get("ordered").filter(|one| !one.is_boolean()) {
            self.problems.push(format!("`{here}.ordered` is {}. It must be true or false", seen(Some(ordered))));
        }
    }

    fn table(&mut self, fields: &Map<String, Value>, here: &str) {
        let columns = match fields.get("columns") {
            Some(Value::Array(columns)) if !columns.is_empty() => columns,
            Some(Value::Array(_)) => {
                self.problems.push(format!("`{here}.columns` is empty, and a table has at least one column"));
                return;
            }
            other => {
                self.problems.push(format!("`{here}.columns` is {}. It must be a list of labels", seen(other)));
                return;
            }
        };
        for (at, column) in columns.iter().enumerate() {
            let place = format!("{here}.columns[{at}]");
            match column {
                Value::String(_) => {}
                Value::Object(shape) => {
                    self.unknown(shape, &["label", "kind", "secondary"], &format!("`{place}`"));
                    self.text(shape.get("label"), &format!("{place}.label"), true, false);
                    self.one_of(shape.get("kind"), &format!("{place}.kind"), &["text", "number", "status"]);
                    if let Some(secondary) = shape.get("secondary").filter(|one| !one.is_boolean()) {
                        self.problems.push(format!("`{place}.secondary` is {}. It must be true or false", seen(Some(secondary))));
                    }
                }
                other => self.problems.push(format!("`{place}` is {}. A column is a label, or `{{label, kind, secondary}}`", kind_of(other))),
            }
        }
        let rows = match fields.get("rows") {
            Some(Value::Array(rows)) => rows,
            other => {
                self.problems.push(format!("`{here}.rows` is {}. It must be a list of rows, each a list of cells", seen(other)));
                return;
            }
        };
        if rows.len() > MOST_TABLE_ROWS {
            self.problems.push(format!("`{here}.rows` holds {} and a table holds at most {MOST_TABLE_ROWS}", rows.len()));
            return;
        }
        match fields.get("row_ids") {
            None => {}
            Some(Value::Array(ids)) if ids.len() != rows.len() => {
                self.problems.push(format!("`{here}.row_ids` holds {} and the table has {} rows. Give each row one id, or leave it out", ids.len(), rows.len()));
            }
            Some(Value::Array(ids)) => {
                for (at, id) in ids.iter().enumerate() {
                    let place = format!("{here}.row_ids[{at}]");
                    self.id_at(Some(id), &place, &place);
                }
            }
            other => self.problems.push(format!("`{here}.row_ids` is {}. It must be a list of ids, one a row", seen(other))),
        }
        for (at, row) in rows.iter().enumerate() {
            let place = format!("{here}.rows[{at}]");
            let Value::Array(cells) = row else {
                self.problems.push(format!("`{place}` is {}. A row is a list of cells", kind_of(row)));
                continue;
            };
            if cells.len() != columns.len() {
                self.problems.push(format!("`{place}` has {} cells, and the table has {} columns", cells.len(), columns.len()));
            }
            for (cell_at, cell) in cells.iter().enumerate() {
                let place = format!("{place}[{cell_at}]");
                match cell {
                    Value::String(_) => {}
                    Value::Object(toned) => {
                        self.unknown(toned, &["text", "tone"], &format!("`{place}`"));
                        self.text(toned.get("text"), &format!("{place}.text"), true, false);
                        match toned.get("tone") {
                            None => self.problems.push(format!("`{place}` needs `tone`. Tones: {}", TONES.join(", "))),
                            tone => self.one_of(tone, &format!("{place}.tone"), &TONES),
                        }
                    }
                    other => self.problems.push(format!("`{place}` is {}. A cell is its words, or `{{text, tone}}`", kind_of(other))),
                }
            }
        }
    }

    /// A chart: one of `spec`, read as a graph is and holding its rows, and `graph`. The spec is kept without the keys
    /// that only style.
    fn chart(&mut self, fields: &mut Map<String, Value>, here: &str) {
        match (fields.get("spec").cloned(), fields.get("graph")) {
            (Some(_), Some(_)) => self.problems.push(format!("`{here}` has both `spec` and `graph`. Give one")),
            (None, None) => self.problems.push(format!("`{here}` needs `spec`, a Vega-Lite spec with its rows in `data.values`, or `graph`, a graph's id")),
            (None, Some(graph)) => self.text(Some(graph), &format!("{here}.graph"), true, true),
            (Some(spec), None) => {
                let at = format!("`{here}.spec`");
                match crate::graph::checked_spec(&spec, &at) {
                    Ok(cleaned) => {
                        if !cleaned.pointer("/data/values").is_some_and(Value::is_array) {
                            self.problems.push(format!(
                                "`{here}.spec.data.values` is missing. A chart carries its rows there, or names a graph it showed with `graph`"
                            ));
                        }
                        fields.insert(String::from("spec"), cleaned);
                    }
                    Err(refusal) => self.problems.push(refusal.to_string()),
                }
            }
        }
    }

    fn takes(&mut self, fields: &Map<String, Value>, here: &str) {
        self.text(fields.get("question"), &format!("{here}.question"), true, true);
        let takes = match fields.get("takes") {
            Some(Value::Array(takes)) => takes,
            other => {
                self.problems.push(format!("`{here}.takes` is {}. It must be a list of `{{id, title, text}}`", seen(other)));
                return;
            }
        };
        if takes.len() < 2 {
            self.problems.push(format!("`{here}.takes` holds {}, and a vote needs at least two", takes.len()));
        }
        let mut seen_ids: BTreeMap<&str, usize> = BTreeMap::new();
        for (at, take) in takes.iter().enumerate() {
            let place = format!("{here}.takes[{at}]");
            let Value::Object(take) = take else {
                self.problems.push(format!("`{place}` is {}. A take is `{{id, title, text}}`", kind_of(take)));
                continue;
            };
            self.unknown(take, &["id", "title", "text"], &format!("`{place}`"));
            self.text(take.get("title"), &format!("{place}.title"), true, true);
            self.text(take.get("text"), &format!("{place}.text"), false, false);
            match take.get("id") {
                Some(Value::String(id)) if !id_shaped(id) => self.problems.push(format!(
                    "`{place}.id` is `{id}`. An id is 1 to {MOST_ID_CHARS} lower case letters, digits and dashes"
                )),
                Some(Value::String(id)) => {
                    if let Some(first) = seen_ids.insert(id.as_str(), at) {
                        self.problems.push(format!("`{place}.id` `{id}` is taken by `{here}.takes[{first}]`"));
                    }
                }
                other => self.problems.push(format!("`{place}.id` is {}. Each take has its own id", seen(other))),
            }
        }
    }

    /// A pull request's card or a Job's, by its reference, with what to draw where Fleet does not have it.
    fn card(&mut self, fields: &Map<String, Value>, here: &str, kind: &str) {
        let place = format!("{here}.ref");
        match fields.get("ref") {
            Some(Value::Object(refers)) => {
                self.unknown(refers, &[kind], &format!("`{place}`"));
                match (kind, refers.get(kind)) {
                    ("pr", Some(number)) if number.as_u64().is_some_and(|number| number > 0) => {}
                    ("pr", other) => self.problems.push(format!("`{place}.pr` is {}. It must be the pull request's number", seen(other))),
                    (_, other) => self.text(other, &format!("{place}.job"), true, true),
                }
            }
            other => self.problems.push(format!("`{place}` is {}. It must be `{{\"{kind}\": …}}`", seen(other))),
        }
        self.snapshot(fields, here);
    }

    /// A plugin's card: the plugin and the kind by name, the resolver's arguments, and what to draw where it does not answer.
    fn plugin(&mut self, fields: &Map<String, Value>, here: &str) {
        for name in ["plugin", "kind"] {
            match fields.get(name) {
                Some(Value::String(word)) if id_shaped(word) => {}
                other => self.problems.push(format!(
                    "`{here}.{name}` is {}. It must be 1 to {MOST_ID_CHARS} lower case letters, digits and dashes",
                    seen(other)
                )),
            }
        }
        match fields.get("ref") {
            Some(refers @ Value::Object(_)) => {
                let weight = crate::encode(refers).map(|text| text.len()).unwrap_or(usize::MAX);
                if weight > MOST_REF_BYTES {
                    self.problems.push(format!("`{here}.ref` is {weight} bytes and holds at most {MOST_REF_BYTES}"));
                }
            }
            other => self.problems.push(format!("`{here}.ref` is {}. It must be an object, the resolver's arguments", seen(other))),
        }
        self.snapshot(fields, here);
    }

    /// What a card draws where Fleet does not have what it refers to.
    fn snapshot(&mut self, fields: &Map<String, Value>, here: &str) {
        match fields.get("snapshot") {
            None => {}
            Some(Value::Object(snapshot)) => {
                let place = format!("{here}.snapshot");
                self.unknown(snapshot, &["title", "state", "line"], &format!("`{place}`"));
                self.text(snapshot.get("title"), &format!("{place}.title"), true, false);
                self.text(snapshot.get("state"), &format!("{place}.state"), false, false);
                self.text(snapshot.get("line"), &format!("{place}.line"), false, false);
            }
            other => self.problems.push(format!("`{here}.snapshot` is {}. It must be `{{title, state, line}}`", seen(other))),
        }
    }

    fn layout(&mut self, fields: &mut Map<String, Value>, here: &str, depth: usize, kind: &str) {
        self.one_of(fields.get("gap"), &format!("{here}.gap"), &GAPS);
        let grid = match kind {
            "grid" => {
                self.whole(fields.get("cols"), &format!("{here}.cols"), 1, u64::from(MOST_COLUMNS), "a grid has 1 to 12 columns");
                Some(fields.get("cols").and_then(Value::as_u64).filter(|cols| (1..=u64::from(MOST_COLUMNS)).contains(cols)).unwrap_or(u64::from(MOST_COLUMNS)))
            }
            _ => {
                self.one_of(fields.get("direction"), &format!("{here}.direction"), &["column", "row"]);
                self.one_of(fields.get("align"), &format!("{here}.align"), &["start", "center", "end", "stretch"]);
                None
            }
        };
        let list = format!("{here}.blocks");
        match fields.get_mut("blocks") {
            Some(Value::Array(blocks)) => self.blocks(blocks, &list, depth + 1, grid),
            other => {
                let other = other.map(|one| kind_of(one)).unwrap_or_else(|| String::from("missing"));
                self.problems.push(format!("`{list}` is {other}. A {kind} holds a list of blocks"));
            }
        }
    }

    fn theme(&mut self, theme: &Value) {
        let keys = match theme {
            Value::String(word) if word == "app" => return,
            Value::Object(keys) => keys,
            other => {
                self.problems.push(format!("`theme` is {}. It is \"app\", or an object of the keys it changes: {}", seen(Some(other)), THEME_FIELDS.join(", ")));
                return;
            }
        };
        self.unknown(keys, &THEME_FIELDS, "`theme`");
        self.one_of(keys.get("mode"), "theme.mode", &MODES);
        self.text(keys.get("neutrals"), "theme.neutrals", false, true);
        match keys.get("accent") {
            None => {}
            Some(Value::String(colour)) if colour.len() == 7 && colour.starts_with('#') && colour[1..].chars().all(|c| c.is_ascii_hexdigit()) => {}
            other => self.problems.push(format!("`theme.accent` is {}. It is one colour written #RRGGBB", seen(other))),
        }
        self.one_of(keys.get("display"), "theme.display", &FAMILIES);
        self.one_of(keys.get("body"), "theme.body", &FAMILIES);
        self.one_of(keys.get("density"), "theme.density", &DENSITIES);
        self.one_of(keys.get("radius"), "theme.radius", &RADII);
        self.one_of(keys.get("dividers"), "theme.dividers", &DIVIDERS);
    }

    fn changes(&mut self, changes: &Value) {
        let Value::Array(lines) = changes else {
            self.problems.push(format!("`changes` is {}. It must be a list of short lines", kind_of(changes)));
            return;
        };
        if lines.len() > MOST_CHANGES {
            self.problems.push(format!("`changes` holds {} lines and holds at most {MOST_CHANGES}", lines.len()));
        }
        for (at, line) in lines.iter().enumerate() {
            match line {
                Value::String(line) if line.chars().count() > MOST_CHANGE_CHARS => {
                    self.problems.push(format!("`changes[{at}]` is longer than {MOST_CHANGE_CHARS} characters"));
                }
                Value::String(_) => {}
                other => self.problems.push(format!("`changes[{at}]` is {}. It must be a string", kind_of(other))),
            }
        }
    }

    fn unknown(&mut self, fields: &Map<String, Value>, allowed: &[&str], here: &str) {
        let strange: Vec<String> = fields.keys().filter(|key| !allowed.contains(&key.as_str())).map(|key| format!("`{key}`")).collect();
        if !strange.is_empty() {
            self.problems.push(format!("{here} has {}, which it does not take. Fields: {}", strange.join(", "), allowed.join(", ")));
        }
    }

    /// A string at `here`: `required` where it must be there, `filled` where it must hold more than spaces.
    fn text(&mut self, value: Option<&Value>, here: &str, required: bool, filled: bool) {
        match value {
            None if !required => {}
            None => self.problems.push(format!("`{here}` is missing. It must be a string")),
            Some(Value::String(text)) if filled && text.trim().is_empty() => self.problems.push(format!("`{here}` is blank")),
            Some(Value::String(_)) => {}
            other => self.problems.push(format!("`{here}` is {}. It must be a string", seen(other))),
        }
    }

    fn one_of(&mut self, value: Option<&Value>, here: &str, allowed: &[&str]) {
        match value {
            None => {}
            Some(Value::String(word)) if allowed.contains(&word.as_str()) => {}
            other => self.problems.push(format!("`{here}` is {}. Allowed: {}", seen(other), allowed.join(", "))),
        }
    }

    /// A whole number from `least` to `most` where there is one, `rule` saying the range.
    fn whole(&mut self, value: Option<&Value>, here: &str, least: u64, most: u64, rule: &str) {
        match value {
            None => {}
            Some(number) if number.as_u64().is_some_and(|number| (least..=most).contains(&number)) => {}
            other => self.problems.push(format!("`{here}` is {}, and {rule}", seen(other))),
        }
    }
}

/// The fields a block of `kind` takes beside the ones every block does.
fn own_fields(kind: &str) -> &'static [&'static str] {
    match kind {
        "prose" => &["text", "size"],
        "heading" => &["text", "level"],
        "list" => &["items", "ordered"],
        "markdown" => &["text"],
        "callout" => &["text", "title"],
        "quote" => &["text", "cite"],
        "code" => &["text", "lang", "run"],
        "table" => &["columns", "rows", "row_ids"],
        "chart" => &["spec", "graph"],
        "takes" => &["question", "takes"],
        "pr" | "job" => &["ref", "snapshot"],
        "plugin" => &["plugin", "kind", "ref", "snapshot"],
        "grid" => &["cols", "gap", "blocks"],
        _ => &["direction", "gap", "align", "blocks"],
    }
}

/// A value as a refusal quotes it: a string by its first words, a number as written, anything else by its kind.
fn seen(value: Option<&Value>) -> String {
    match value {
        None => String::from("missing"),
        Some(Value::String(said)) => format!("`{}`", said.chars().take(40).collect::<String>()),
        Some(Value::Number(number)) => number.to_string(),
        Some(other) => kind_of(other),
    }
}

pub(crate) fn kind_of(value: &Value) -> String {
    String::from(match value {
        Value::Null => "null",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    })
}
