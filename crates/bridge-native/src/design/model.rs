//! What the Design place shows, worked out from its components: which cards stand in Needs your review and which in the library,
//! in the order the sort names and narrowed by the find box's words, and where the arrows take the keys across the grid.

use crate::job_view::rank::Pose;

/// How many cards stand across a row.
pub const ACROSS: usize = 3;

/// What sort of thing a component is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Block,
    Card,
    Part,
}

impl Kind {
    pub fn said(self) -> &'static str {
        match self {
            Kind::Block => "Block",
            Kind::Card => "Card",
            Kind::Part => "Part",
        }
    }
}

/// Where a component stands: proposed by a Job and waiting for his Approve, or in the library.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    Proposed { by: String, ago: String, changes_asked: bool },
    Library,
}

/// A chip as a specimen draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChipFace {
    Merged,
    Running,
    Failed,
    Queued,
    Held,
}

/// A button as a specimen draws it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonFace {
    Primary,
    Secondary,
    Off,
}

/// A component drawn live: the rank block, a block page on fixture data, a chip or a button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Specimen {
    /// The live rank block, which takes drags and keys.
    RankLive,
    /// The rank block in one pose, taking no press.
    Rank(Pose),
    /// The block document of this title in the fixture, drawn as its card's miniature.
    Page(String),
    Chip(ChipFace),
    Button(ButtonFace),
    /// A key this build has no drawing for: one muted line says so.
    Unknown(String),
    /// A component that names no state: nothing is drawn.
    Blank,
}

impl Specimen {
    /// The specimen a key names, as Fleet keeps it in a component's states: `rank`, `rank:lifted`, `rank:keys`,
    /// `chip:merged|running|failed|queued|held`, `button:primary|secondary|off` and `page:<title>`. Any other key is
    /// [`Specimen::Unknown`], which draws a line saying so. Whether a `page:` title has a document is for the drawing to find.
    pub fn from_key(key: &str) -> Specimen {
        match key {
            "rank" => Specimen::RankLive,
            "rank:lifted" => Specimen::Rank(Pose::Lifted { from: 1, to: 2 }),
            "rank:keys" => Specimen::Rank(Pose::Keys { at: 1 }),
            "chip:merged" => Specimen::Chip(ChipFace::Merged),
            "chip:running" => Specimen::Chip(ChipFace::Running),
            "chip:failed" => Specimen::Chip(ChipFace::Failed),
            "chip:queued" => Specimen::Chip(ChipFace::Queued),
            "chip:held" => Specimen::Chip(ChipFace::Held),
            "button:primary" => Specimen::Button(ButtonFace::Primary),
            "button:secondary" => Specimen::Button(ButtonFace::Secondary),
            "button:off" => Specimen::Button(ButtonFace::Off),
            other => match other.strip_prefix("page:") {
                Some(title) if !title.is_empty() => Specimen::Page(title.to_string()),
                _ => Specimen::Unknown(other.to_string()),
            },
        }
    }

    /// The key that names it: what [`Specimen::from_key`] reads back as the same specimen. None for one that was never named.
    pub fn key(&self) -> Option<String> {
        Some(match self {
            Specimen::RankLive => "rank".into(),
            Specimen::Rank(Pose::Rest) => "rank".into(),
            Specimen::Rank(Pose::Lifted { .. }) => "rank:lifted".into(),
            Specimen::Rank(Pose::Keys { .. }) => "rank:keys".into(),
            Specimen::Chip(face) => format!("chip:{}", match face {
                ChipFace::Merged => "merged",
                ChipFace::Running => "running",
                ChipFace::Failed => "failed",
                ChipFace::Queued => "queued",
                ChipFace::Held => "held",
            }),
            Specimen::Button(face) => format!("button:{}", match face {
                ButtonFace::Primary => "primary",
                ButtonFace::Secondary => "secondary",
                ButtonFace::Off => "off",
            }),
            Specimen::Page(title) => format!("page:{title}"),
            Specimen::Unknown(key) => key.clone(),
            Specimen::Blank => return None,
        })
    }

    /// What a component's card draws for its first state: the rank stands still there, as it takes no press on a card.
    pub fn on_card(&self) -> Specimen {
        match self {
            Specimen::RankLive => Specimen::Rank(Pose::Rest),
            other => other.clone(),
        }
    }
}

/// One state on a component's page: what it is called and what draws it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct State {
    pub label: String,
    pub specimen: Specimen,
}

/// A feature of the catalog that uses a component: its slug, which opens its page, and its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Used {
    pub slug: String,
    pub title: String,
}

/// One file a component is made of: its path from the repository's root, and one short line of what it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub path: String,
    pub holds: String,
}

/// A pull request that changed a component, the Job that made it and how long ago it landed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub number: u64,
    pub title: String,
    pub job: String,
    pub ago: String,
    /// As the forge names it, `owner/name`, and the served repository's id: both empty on the fixtures, which Reviews opens
    /// from what it holds.
    pub repository: String,
    pub manifest: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Component {
    pub name: String,
    pub kind: Kind,
    pub standing: Standing,
    /// How long ago it was made or proposed, in minutes: the Recent sort's order.
    pub minutes_ago: u32,
    /// What its card in the grid draws.
    pub face: Specimen,
    pub states: Vec<State>,
    pub used_in: Vec<Used>,
    pub files: Vec<File>,
    /// The design tokens it draws with, by name. A colour token draws with a swatch of its value.
    pub tokens: Vec<String>,
    /// The pull requests that changed it, newest first.
    pub changes: Vec<Change>,
}

impl Component {
    pub fn proposed(&self) -> bool {
        matches!(self.standing, Standing::Proposed { .. })
    }

    /// The line under the name on its page.
    pub fn line(&self) -> String {
        match &self.standing {
            Standing::Proposed { by, ago, .. } => format!("{} \u{b7} proposed by {by}, {ago} ago \u{b7} not in the library yet", self.kind.said()),
            Standing::Library => format!("{} \u{b7} in the library", self.kind.said()),
        }
    }

    /// Whether the find box's words find it: in its name or its kind, in any case.
    fn found_by(&self, words: &str) -> bool {
        let words = words.trim().to_lowercase();
        words.is_empty() || self.name.to_lowercase().contains(&words) || self.kind.said().to_lowercase().contains(&words)
    }
}

/// The components a feature uses, by name, in the order they are held.
pub fn used_by(all: &[Component], slug: &str) -> Vec<String> {
    all.iter().filter(|component| component.used_in.iter().any(|used| used.slug == slug)).map(|component| component.name.clone()).collect()
}

/// The order the cards stand in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Kind,
    Recent,
}

impl Sort {
    pub const ALL: [Sort; 2] = [Sort::Kind, Sort::Recent];

    pub fn said(self) -> &'static str {
        match self {
            Sort::Kind => "Kind",
            Sort::Recent => "Recent",
        }
    }

    pub fn id(self) -> &'static str {
        match self {
            Sort::Kind => "design-sort-kind",
            Sort::Recent => "design-sort-recent",
        }
    }
}

/// The place's two sections.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    NeedsReview,
    Library,
}

impl Section {
    pub fn said(self) -> &'static str {
        match self {
            Section::NeedsReview => "Needs your review",
            Section::Library => "Blocks and cards",
        }
    }
}

/// The sections with cards to show, each with its components by their place in `all`, in the sort's order.
pub fn shown(all: &[Component], words: &str, sort: Sort) -> Vec<(Section, Vec<usize>)> {
    let mut sections = Vec::new();
    for section in [Section::NeedsReview, Section::Library] {
        let mut at: Vec<usize> = (0..all.len()).filter(|one| all[*one].proposed() == (section == Section::NeedsReview) && all[*one].found_by(words)).collect();
        match sort {
            Sort::Kind => at.sort_by_key(|one| (all[*one].kind, all[*one].name.clone())),
            Sort::Recent => at.sort_by_key(|one| all[*one].minutes_ago),
        }
        if !at.is_empty() {
            sections.push((section, at));
        }
    }
    sections
}

/// Where an arrow takes the keys from the card of component `from`: along the cards in order for left and right, a row up
/// or down the same column for up and down, into the next section's nearest row. None where it goes nowhere.
pub fn moved(sections: &[(Section, Vec<usize>)], from: usize, key: &str) -> Option<usize> {
    let flat: Vec<usize> = sections.iter().flat_map(|(_, cards)| cards.iter().copied()).collect();
    let at = flat.iter().position(|one| *one == from)?;
    match key {
        "left" => at.checked_sub(1).map(|to| flat[to]),
        "right" => flat.get(at + 1).copied(),
        "up" | "down" => {
            // Each row of each section, top to bottom, as lists of cards.
            let rows: Vec<&[usize]> = sections.iter().flat_map(|(_, cards)| cards.chunks(ACROSS)).collect();
            let (row, column) = rows.iter().enumerate().find_map(|(row, cards)| cards.iter().position(|one| *one == from).map(|column| (row, column)))?;
            let to = if key == "up" { row.checked_sub(1)? } else { row + 1 };
            let cards = rows.get(to)?;
            cards.get(column.min(cards.len() - 1)).copied()
        }
        _ => None,
    }
}
