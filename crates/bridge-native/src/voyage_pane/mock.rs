//! The Voyage pane's fixture: the File viewer Voyage as the approved hi-fi sketch draws it. No Fleet wire carries a Voyage yet,
//! so every line here is the walk's own.

use crate::crew::Crew;
use crate::pane_parts::Tone;

/// One line of the plan: its state as a glyph, the work, who is on it, and the chip that says where it stands.
pub struct Item {
    pub words: &'static str,
    pub tone: Tone,
    pub glyph: &'static str,
    /// What the glyph says, as its tooltip.
    pub state: &'static str,
    /// The crew member working it, shown before the chip.
    pub crew: Option<Crew>,
    pub chip: &'static str,
    pub chip_glyph: Option<&'static str>,
    /// Lit in the waiting hue: the line that needs a look.
    pub lit: bool,
}

pub const PLAN: [Item; 4] = [
    Item { words: "Viewer reads and saves through Fleet", tone: Tone::Done, glyph: "circle-check", state: "Done", crew: None, chip: "In the branch", chip_glyph: None, lit: false },
    Item { words: "Files pane opens files in the viewer", tone: Tone::Waiting, glyph: "eye", state: "Being reviewed", crew: Some(Crew::Bosun), chip: "Bosun reviewing", chip_glyph: None, lit: true },
    Item { words: "Tool-call file tabs open in the viewer", tone: Tone::Running, glyph: "loader-circle", state: "Building", crew: None, chip: "Watch 2 building", chip_glyph: Some("hammer"), lit: false },
    Item { words: "Paths pressable in thread prose and Design", tone: Tone::Quiet, glyph: "circle", state: "Not started", crew: None, chip: "Waits on 2 and 3", chip_glyph: None, lit: false },
];

/// A node of the dependency picture: the item's number and its short name, ringed in its state's hue where it has one.
pub struct Node {
    pub n: u8,
    pub words: &'static str,
    pub tone: Option<Tone>,
}

/// The three columns of what depends on what, left to right.
pub const COLUMNS: [&[Node]; 3] = [
    &[Node { n: 1, words: "Read and save", tone: Some(Tone::Done) }],
    &[Node { n: 2, words: "Files pane", tone: Some(Tone::Waiting) }, Node { n: 3, words: "Tool-call tabs", tone: Some(Tone::Running) }],
    &[Node { n: 4, words: "Paths", tone: None }],
];

/// A row of the tree on the left: its glyph (a place has one, a Voyage under Voyages has none), its words, and whether it is
/// the one open or carries the mark that something waits.
pub struct Place {
    pub glyph: Option<&'static str>,
    pub words: &'static str,
    pub sub: bool,
    pub open: bool,
    pub marked: bool,
}

pub const TREE: [Place; 9] = [
    Place { glyph: Some("bell"), words: "Sittings", sub: false, open: false, marked: true },
    Place { glyph: Some("activity"), words: "Home", sub: false, open: false, marked: false },
    Place { glyph: Some("rocket"), words: "Voyages", sub: false, open: false, marked: false },
    Place { glyph: None, words: "File viewer", sub: true, open: true, marked: false },
    Place { glyph: None, words: "Project window tree", sub: true, open: false, marked: false },
    Place { glyph: None, words: "Pacing", sub: true, open: false, marked: false },
    Place { glyph: Some("terminal"), words: "Skiffs", sub: false, open: false, marked: false },
    Place { glyph: Some("user"), words: "Crew", sub: false, open: false, marked: false },
    Place { glyph: Some("sliders-horizontal"), words: "Rules", sub: false, open: false, marked: false },
];

/// Who wrote a note.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Author {
    You,
    Crew(Crew),
}

/// The notes already kept on the Voyage.
pub fn notes() -> Vec<(Author, String)> {
    vec![
        (Author::You, "Search inside files later, its own Voyage?".to_string()),
        (Author::Crew(Crew::Bosun), "Viewer tab titles could carry the repo name".to_string()),
    ]
}

/// The crew now: who is up, and who is resting.
pub const CREW_NOW: [(Crew, bool); 5] = [(Crew::FirstMate, true), (Crew::Navigator, true), (Crew::Bosun, true), (Crew::Carpenter, false), (Crew::Lookout, false)];
