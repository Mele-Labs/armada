//! A document written as blocks: `write_document`.
//!
//! **A Job owns where blocks go; Bridge owns how they look.** A document is a title, a kind, a theme
//! and a list of blocks. A block says what it holds and, in a grid, how many of twelve columns it
//! spans. Sizes and gaps are tokens, never pixels, so a Job can lay a document out any way it likes
//! and still cannot break the look. The design is the page "A better way of working in Armada",
//! sections *Documents as blocks* to *Writing, at the lowest token cost*.
//!
//! **Every block has an id**, so a note stays on it across revisions and a Job changes one block
//! without sending the rest. A Job may leave ids out, and Fleet gives each block it writes one.

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::graph::Spec;
use crate::SessionId;

/// The checks a document is read by, each problem named by its place.
mod check;
/// JSON Patch by block id.
mod patch;
/// Blocks as Markdown and Markdown as blocks: a draft's two forms.
pub mod markdown;
/// A plugin's card, put in its place by what the plugin answered.
mod plugin;

pub use patch::patched;
pub use plugin::{read_answer, PluginAsk, MOST_ANSWER_BLOCKS};
pub use check::{id_shaped, read_document, DocumentProblems, MOST_CHANGES, MOST_CHANGE_CHARS, MOST_DEPTH, MOST_ROW_SPAN};

/// Most columns a grid divides its width into.
pub const MOST_COLUMNS: u8 = 12;
/// Most characters in a block id: lower case letters, digits and dashes.
pub const MOST_ID_CHARS: usize = 40;
/// Most blocks one document holds, nested ones counted.
pub const MOST_BLOCKS: usize = 400;
/// Most rows one table holds in the page. A longer table is a feed, which comes later.
pub const MOST_TABLE_ROWS: usize = 500;
/// Most the document weighs once written.
pub const MOST_DOCUMENT_BYTES: usize = 512 * 1024;
/// Ids a block may not take, since a patch's path names the document's own fields by them.
pub const RESERVED_IDS: [&str; 5] = ["title", "kind", "theme", "blocks", "changes"];

/// A document written as blocks, as Fleet keeps each revision of it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct BlockDocument {
    pub title: String,
    /// What sort of document it is, in a word or two, such as `findings`, `design review` or
    /// `decision`. The header's quiet line opens with it.
    pub kind: String,
    #[serde(default, skip_serializing_if = "DocumentTheme::is_app")]
    pub theme: DocumentTheme,
    /// What this revision changed, a short line each, written by the Job with the write. Empty on a
    /// first revision, and on a write that names none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<String>,
    pub blocks: Vec<Block>,
}

/// The theme a document wears: Armada's own, `"app"`, or Armada's own with single keys changed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum DocumentTheme {
    /// `"app"`: the theme he picked in Settings, which follows his Mac when set to.
    App(AppTheme),
    Keys(ThemeKeys),
}

/// The one word `"app"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppTheme {
    App,
}

impl Default for DocumentTheme {
    fn default() -> Self {
        DocumentTheme::App(AppTheme::App)
    }
}

impl DocumentTheme {
    pub fn is_app(&self) -> bool {
        matches!(self, DocumentTheme::App(_))
    }

    /// The keys changed, none for Armada's own.
    pub fn keys(&self) -> Option<&ThemeKeys> {
        match self {
            DocumentTheme::App(_) => None,
            DocumentTheme::Keys(keys) => Some(keys),
        }
    }
}

/// The theme keys a document or a project may change. **Every key left out is Armada's own.**
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ThemeKeys {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<ThemeMode>,
    /// An installed theme's name, such as `nord`, whose neutrals the document takes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub neutrals: Option<String>,
    /// One colour as `#RRGGBB`. Tints and chart shades are derived from it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display: Option<Family>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub body: Option<Family>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Density>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub radius: Option<Radius>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dividers: Option<Dividers>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThemeMode {
    App,
    System,
    Dark,
    Light,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    Sans,
    Serif,
    Mono,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Density {
    Airy,
    Regular,
    Compact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Radius {
    None,
    Sm,
    Md,
    Lg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Dividers {
    Hairline,
    None,
}

/// One block: its id, where it sits, and what it holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Block {
    /// Lower case letters, digits and dashes, unique in the document. Fleet gives one to a block
    /// written without.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// In a grid, how many of its columns the block takes. Absent, it takes the whole row.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub span: Option<u8>,
    /// In a grid, how many rows the block takes. Absent, one. Not `rows`, which is a table's own.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_span: Option<u8>,
    /// What the block sits on. Absent, the page itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Surface>,
    /// A tint's hue, and a callout's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tone: Option<Tone>,
    #[serde(flatten)]
    pub body: BlockBody,
}

/// What a block holds, named by its `type`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BlockBody {
    /// Inline markdown: `**strong**`, `*emphasis*`, `` `code` ``, `[words](https://…)` and
    /// `[words](#block-id)`, which jumps to that block.
    Prose {
        text: String,
        #[serde(default, skip_serializing_if = "ProseSize::is_body")]
        size: ProseSize,
    },
    /// A section's title. A level-2 heading is an entry of the contents.
    Heading {
        text: String,
        #[serde(default = "section_level", skip_serializing_if = "is_section_level")]
        level: u8,
    },
    /// Items one under another, each inline markdown as a prose block's: numbered where `ordered`, bulleted where not.
    List {
        items: Vec<String>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        ordered: bool,
    },
    /// Markdown, CommonMark with GFM's tables, drawn as the blocks it reads as (`blocks::markdown::blocks_of`). A note on
    /// its words, a table cell's or a list item's too, names this block.
    Markdown { text: String },
    /// Words set apart in their `tone`.
    Callout {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
    },
    Quote {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        cite: Option<String>,
    },
    Code {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lang: Option<String>,
        /// A command he may run on his Mac with one press, as a `bash` block in the thread offers. Every code block
        /// has Copy.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        run: bool,
    },
    /// Rows on the page with hairlines between them. A row holds one cell per column. A text cell's words are inline
    /// markdown as a prose block's are (`code`, **strong**, *em*, links); a status or a number cell is read as written.
    Table {
        columns: Vec<Column>,
        rows: Vec<Vec<Cell>>,
        /// Each row's id, one a row in order, so a note on a row and a press on it name the row across revisions: shaped
        /// as a block's id and unique with them. A row with one takes Discuss. Absent, the rows have none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        row_ids: Vec<String>,
    },
    /// A chart: a Vega-Lite `spec` with its rows in `data.values`, or `graph`, a graph the Job showed
    /// with `show_graph`, by its id, which stays live. One of the two.
    Chart {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        spec: Option<Spec>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        graph: Option<String>,
    },
    /// Takes put to him to pick one of. The block's id is the vote's id, so `cast_page_vote` names it.
    Takes {
        question: String,
        takes: Vec<Take>,
    },
    /// A pull request's card, filled from Fleet while Fleet has it, and from `snapshot` where not.
    Pr {
        #[serde(rename = "ref")]
        refers: PrRef,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snapshot: Option<CardSnapshot>,
    },
    /// A Job's card, filled from Fleet while Fleet has it, and from `snapshot` where not.
    Job {
        #[serde(rename = "ref")]
        refers: JobRef,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snapshot: Option<CardSnapshot>,
    },
    /// A card a plugin fills: Fleet calls the resolver the plugin names for `kind`, with `ref` as its arguments, and
    /// serves the blocks it answers in this one's place, or `snapshot` where the plugin does not answer. **Bridge never
    /// draws one**: Fleet has put something else in its place before a document is served.
    Plugin {
        /// The plugin's name, its mod's folder.
        plugin: String,
        /// The kind of reference, one the plugin's `plugin.toml` names a resolver for.
        kind: String,
        /// The resolver tool's arguments.
        #[serde(rename = "ref")]
        refers: serde_json::Map<String, Value>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        snapshot: Option<CardSnapshot>,
    },
    /// Blocks laid on a grid of `cols` columns, each taking its `span`. On a narrow pane or a phone
    /// it falls back to one column in the order written.
    Grid {
        #[serde(default = "all_columns", skip_serializing_if = "is_all_columns")]
        cols: u8,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gap: Option<Gap>,
        blocks: Vec<Block>,
    },
    /// Blocks in a column, or in a row.
    Stack {
        #[serde(default, skip_serializing_if = "Direction::is_column")]
        direction: Direction,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        gap: Option<Gap>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        align: Option<Align>,
        blocks: Vec<Block>,
    },
}

fn section_level() -> u8 {
    2
}

fn is_section_level(level: &u8) -> bool {
    *level == 2
}

fn all_columns() -> u8 {
    MOST_COLUMNS
}

fn is_all_columns(cols: &u8) -> bool {
    *cols == MOST_COLUMNS
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProseSize {
    /// The opening paragraph, set larger.
    Lead,
    #[default]
    Body,
    Small,
}

impl ProseSize {
    pub fn is_body(&self) -> bool {
        *self == ProseSize::Body
    }
}

/// What a block sits on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    /// The page itself, with hairline dividers between blocks.
    Flat,
    Card,
    Sunken,
    /// A tint of the block's `tone`.
    Tint,
}

/// What a colour says. Bridge draws each in the theme's hue for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tone {
    Neutral,
    Accent,
    Info,
    Success,
    Caution,
    Danger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gap {
    Sm,
    Md,
    Lg,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Column,
    Row,
}

impl Direction {
    pub fn is_column(&self) -> bool {
        *self == Direction::Column
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

/// A table's column: its label, or the label with how its cells read.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Column {
    Label(String),
    Shaped(ColumnShape),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnShape {
    pub label: String,
    #[serde(default, skip_serializing_if = "CellKind::is_text")]
    pub kind: CellKind,
    /// Hidden first where the pane is too narrow for every column.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub secondary: bool,
}

impl Column {
    pub fn label(&self) -> &str {
        match self {
            Column::Label(label) => label,
            Column::Shaped(shape) => &shape.label,
        }
    }

    pub fn kind(&self) -> CellKind {
        match self {
            Column::Label(_) => CellKind::Text,
            Column::Shaped(shape) => shape.kind,
        }
    }

    pub fn secondary(&self) -> bool {
        matches!(self, Column::Shaped(shape) if shape.secondary)
    }
}

/// How a column's cells read.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellKind {
    #[default]
    Text,
    /// Right-aligned.
    Number,
    /// A dot in the cell's tone and a word that never wraps.
    Status,
}

impl CellKind {
    pub fn is_text(&self) -> bool {
        *self == CellKind::Text
    }
}

/// One cell: its words, or its words with a tone, which a status column draws as its dot. The words of a text cell are
/// inline markdown, read as a prose block's are, with `code`, **strong**, *em* and [links](https://...);
/// the wire shape is still a string. A status cell's words are one word, drawn as it is written beside its dot.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Cell {
    Text(String),
    Toned { text: String, tone: Tone },
}

impl Cell {
    pub fn text(&self) -> &str {
        match self {
            Cell::Text(text) | Cell::Toned { text, .. } => text,
        }
    }

    pub fn tone(&self) -> Option<Tone> {
        match self {
            Cell::Text(_) => None,
            Cell::Toned { tone, .. } => Some(*tone),
        }
    }
}

/// One take of a takes block. The first is the Job's pick.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Take {
    pub id: String,
    pub title: String,
    /// Inline markdown, as a prose block's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrRef {
    pub pr: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobRef {
    pub job: String,
}

/// What a card draws where Fleet does not have what it refers to: an export, or another Mac.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardSnapshot {
    pub title: String,
    /// Where it stood, in a word, such as `merged` or `building`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state: Option<String>,
    /// One line under the title, such as `3 of 5 tasks`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
}

impl Block {
    /// The blocks a layout block holds, empty for every other.
    pub fn children(&self) -> &[Block] {
        match &self.body {
            BlockBody::Grid { blocks, .. } | BlockBody::Stack { blocks, .. } => blocks,
            _ => &[],
        }
    }
}

impl BlockDocument {
    /// Every block, a layout block before what it holds, in the order written.
    pub fn every_block(&self) -> Vec<&Block> {
        fn walk<'a>(blocks: &'a [Block], into: &mut Vec<&'a Block>) {
            for block in blocks {
                into.push(block);
                walk(block.children(), into);
            }
        }
        let mut all = Vec::new();
        walk(&self.blocks, &mut all);
        all
    }
}

/// What a block document's file name ends in. **A document is drawn as blocks where its path ends so**, and
/// as a page where it ends in `.html` or `.md`: the artifact is a `Page` either way.
pub const BLOCKS_SUFFIX: &str = ".json";

/// Whether the document at `path`, a `Page` artifact's id, is written as blocks.
pub fn is_block_document(path: &str) -> bool {
    path.ends_with(BLOCKS_SUFFIX)
}

/// Most characters in a document's name, the file stem.
pub const MOST_NAME_CHARS: usize = 60;

/// JSON as the agent sent it: a whole document, or one op of a patch. **Read only through [`WriteDocument::written`]**,
/// so every problem in it is named by its place.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RawJson(pub(crate) Value);

impl From<Value> for RawJson {
    fn from(value: Value) -> Self {
        RawJson(value)
    }
}

/// `write_document`: a Job writes a document as blocks, whole or as a patch of its newest revision by block id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct WriteDocument {
    /// The file stem, 1 to 60 lower case letters, digits and dashes. The document is `.armada/documents/<name>.json`.
    pub name: String,
    /// The whole document. One of this and `patch`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<RawJson>,
    /// Ops on the newest revision, by block id. One of this and `document`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<Vec<RawJson>>,
    /// What this revision changed, a short line each. **Replaces the earlier revision's**, and absent is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<String>,
    /// Put this revision to him to approve or send back, as a page marked `armada-review` is.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub review: bool,
    /// Which session writes it. **Read only where the connection places no hosted session**, as `ShowWindow`'s.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<SessionId>,
}

impl WriteDocument {
    /// What is wrong with `name`, where anything.
    pub fn name_problem(&self) -> Option<String> {
        let name = self.name.as_str();
        let shaped = !name.is_empty() && name.len() <= MOST_NAME_CHARS && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        (!shaped).then(|| format!("`name` is `{name}`. A name is 1 to {MOST_NAME_CHARS} lower case letters, digits and dashes, with no `.json`"))
    }

    /// The document this write makes, `newest` being the revision kept last where there is one: the whole document
    /// sent, or the patch applied to `newest`, with this write's `changes`, checked whole.
    pub fn written(&self, newest: Option<&BlockDocument>) -> Result<BlockDocument, DocumentProblems> {
        let mut value = match (&self.document, &self.patch, newest) {
            (Some(document), None, _) => document.0.clone(),
            (None, Some(ops), Some(newest)) => {
                let ops: Vec<Value> = ops.iter().map(|op| op.0.clone()).collect();
                let base = serde_json::to_value(newest).map_err(|why| DocumentProblems::one(format!("the newest revision does not read: {why}")))?;
                patch::patched(base, &ops)?
            }
            (None, Some(_), None) => return Err(DocumentProblems::one("`patch` changes a document already written, and none is")),
            _ => return Err(DocumentProblems::one("give one of `document`, the whole document, and `patch`, ops on the newest revision")),
        };
        let changes: Vec<Value> = self.changes.iter().map(|line| line.trim()).filter(|line| !line.is_empty()).map(|line| Value::String(line.to_string())).collect();
        if let Value::Object(fields) = &mut value {
            match changes.is_empty() {
                true => fields.remove("changes"),
                false => fields.insert(String::from("changes"), Value::Array(changes)),
            };
        }
        read_document(value)
    }
}

/// A revision Fleet kept, read back by the rules it was written by.
pub fn read_kept(bytes: &[u8]) -> Result<BlockDocument, DocumentProblems> {
    let value: Value = crate::decode("a block document", bytes).map_err(|why| DocumentProblems::one(format!("the document is not JSON: {}", why.why)))?;
    read_document(value)
}

/// What `write_document` answers: never the document, so a Job's write costs it no tokens back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentWritten {
    /// The document's id, Fleet's copy of it, as `get_job_artifacts` names it.
    pub path: String,
    /// The newest revision's number, the one this write kept, or the newest where it held the same document.
    pub revision: u32,
    /// Every block's id in document order, a layout block before what it holds.
    pub ids: Vec<String>,
}

impl BlockBody {
    /// The words a person reads in the block itself, not in the blocks it holds.
    fn words_mut(&mut self) -> Vec<&mut String> {
        match self {
            BlockBody::Prose { text, .. } | BlockBody::Heading { text, .. } | BlockBody::Code { text, .. } | BlockBody::Markdown { text } => vec![text],
            BlockBody::List { items, .. } => items.iter_mut().collect(),
            BlockBody::Callout { text, title } => std::iter::once(text).chain(title.as_mut()).collect(),
            BlockBody::Quote { text, cite } => std::iter::once(text).chain(cite.as_mut()).collect(),
            BlockBody::Table { columns, rows, .. } => {
                let labels = columns.iter_mut().map(|column| match column {
                    Column::Label(label) => label,
                    Column::Shaped(shape) => &mut shape.label,
                });
                let cells = rows.iter_mut().flatten().map(|cell| match cell {
                    Cell::Text(text) | Cell::Toned { text, .. } => text,
                });
                labels.chain(cells).collect()
            }
            BlockBody::Takes { question, takes } => {
                std::iter::once(question).chain(takes.iter_mut().flat_map(|take| std::iter::once(&mut take.title).chain(take.text.as_mut()))).collect()
            }
            BlockBody::Plugin { .. } => Vec::new(),
            BlockBody::Pr { .. } | BlockBody::Job { .. } | BlockBody::Chart { .. } | BlockBody::Grid { .. } | BlockBody::Stack { .. } => Vec::new(),
        }
    }

    fn words(&self) -> String {
        squeezed(&self.clone().words_mut().iter().map(|one| one.as_str()).collect::<Vec<_>>().join(" "))
    }

    /// The words as the page draws them, with no inline Markdown in them: what he selects.
    fn read_words(&self) -> String {
        squeezed(&self.clone().words_mut().iter().map(|one| unmarked(one)).collect::<Vec<_>>().join(" "))
    }
}

impl BlockDocument {
    /// Every block's id, in the order [`Self::every_block`] reads them. A document read by [`read_document`] gives each
    /// block one.
    pub fn ids(&self) -> Vec<String> {
        self.every_block().into_iter().filter_map(|block| block.id.clone()).collect()
    }

    /// Where `quote` stands, as a margin thread finds it: `None` where no block holds it, else the level-2 heading it
    /// comes under, where one does. A level-2 heading comes under itself.
    pub fn passage(&self, quote: &str) -> Option<Option<String>> {
        let quote = squeezed(&unmarked(quote));
        if quote.is_empty() {
            return None;
        }
        let mut section = None;
        for block in self.every_block() {
            if let BlockBody::Heading { text, level: 2 } = &block.body {
                section = Some(squeezed(text)).filter(|text| !text.is_empty());
            }
            if block.body.read_words().contains(&quote) {
                return Some(section);
            }
        }
        None
    }

    /// The document with `struck` read as `added` in one place: in the block `block` names, else in the first block
    /// that holds `quote`, else the first that holds `struck`. A suggested edit on a margin thread.
    pub fn edited(&self, block: Option<&str>, quote: &str, struck: &str, added: &str) -> Result<BlockDocument, String> {
        if struck.trim().is_empty() {
            return Err(String::from("an edit strikes words the document holds: `struck` is empty"));
        }
        let quote = squeezed(quote);
        // A note on a table's row is on its table.
        let found = block.map(|id| self.row_holder(id).unwrap_or_else(|| id.to_string())).or_else(|| {
            let blocks = self.every_block();
            let holding = |words: &str| blocks.iter().find(|one| one.body.words().contains(words)).and_then(|one| one.id.clone());
            holding(&quote).or_else(|| holding(struck))
        });
        let mut edited = self.clone();
        let target = found.as_deref().and_then(|id| block_mut(&mut edited.blocks, id));
        let Some(target) = target else {
            return Err(format!("the document holds no block with \"{struck}\". Rewrite the block with write_document"));
        };
        let id = target.id.clone().unwrap_or_default();
        match target.body.words_mut().into_iter().find(|words| words.contains(struck)) {
            Some(words) => {
                *words = words.replacen(struck, added, 1);
                Ok(edited)
            }
            None => Err(format!("block `{id}` holds no \"{struck}\" in one run of words: strike words exactly as they read")),
        }
    }

    /// The id of the table whose rows include one of id `row`, where one does.
    pub fn row_holder(&self, row: &str) -> Option<String> {
        self.every_block().into_iter().find(|block| matches!(&block.body, BlockBody::Table { row_ids, .. } if row_ids.iter().any(|one| one == row))).and_then(|block| block.id.clone())
    }
}

/// The block with id `id`, wherever it is nested.
fn block_mut<'a>(blocks: &'a mut [Block], id: &str) -> Option<&'a mut Block> {
    for block in blocks {
        if block.id.as_deref() == Some(id) {
            return Some(block);
        }
        if let BlockBody::Grid { blocks, .. } | BlockBody::Stack { blocks, .. } = &mut block.body {
            if let Some(found) = block_mut(blocks, id) {
                return Some(found);
            }
        }
    }
    None
}

/// Words with every run of white space one space, and none at either end.
/// Inline Markdown as it reads: a link its words, and the marks of strong, emphasis and code dropped.
fn unmarked(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find('[') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        match after.find("](").and_then(|close| after[close..].find(')').map(|end| (close, close + end))) {
            Some((close, end)) => {
                out.push_str(&after[..close]);
                rest = &after[end + 1..];
            }
            None => {
                out.push('[');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out.replace(['*', '`'], "")
}

fn squeezed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
