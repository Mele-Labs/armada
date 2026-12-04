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

use crate::graph::Spec;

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
    /// In a grid, how many rows the block takes. Absent, one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rows: Option<u8>,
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
    },
    /// Rows on the page with hairlines between them. A row holds one cell per column.
    Table {
        columns: Vec<Column>,
        rows: Vec<Vec<Cell>>,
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

/// One cell: its words, or its words with a tone, which a status column draws as its dot.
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
