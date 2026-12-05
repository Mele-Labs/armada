//! The Design place on fixtures: two components a Job proposed and six in the library, the rank block's rows, and the block
//! documents the cards draw (`fixtures/design-place.json`). Nothing here is read from Fleet yet.

use super::model::{ButtonFace, ChipFace, Component, Kind, Specimen, Standing, State, Used};
use crate::job_view::rank::{Item, Pose};

/// The scenario that opens the app on the Design place.
pub const SCENARIO: &str = "design-place";

/// The rank block's rows, in the order a Job wrote them.
pub fn rank_items() -> Vec<Item> {
    ["Pull request panel", "Needs you band", "Design place", "Vitals by Job"].into_iter().map(Item::new).collect()
}

/// The block documents the cards draw, by title.
pub fn documents() -> Vec<ipc::blocks::BlockDocument> {
    ipc::decode("BlockDocument list", include_bytes!("../../fixtures/design-place.json")).unwrap_or_else(|why| panic!("the Design place fixture does not decode: {why}"))
}

const BLOCK_DOCUMENTS: Used = Used { slug: "block-documents", title: "Block documents" };
const TAKES_AND_VOTES: Used = Used { slug: "takes-and-votes", title: "Takes and votes" };
const PLUGINS: Used = Used { slug: "plugins", title: "Plugins" };
const REVIEWS: Used = Used { slug: "reviews", title: "Reviews" };
const JOB_LIST: Used = Used { slug: "job-list-and-live-status", title: "Job list and live status" };
const VITALS: Used = Used { slug: "vitals", title: "Vitals" };

fn at_rest(specimen: Specimen) -> Vec<State> {
    vec![State { label: "At rest", specimen }]
}

pub fn components() -> Vec<Component> {
    vec![
        Component {
            name: "Rank",
            kind: Kind::Block,
            standing: Standing::Proposed { by: "Block documents", ago: "2h", changes_asked: false },
            minutes_ago: 120,
            face: Specimen::Rank(Pose::Rest),
            states: vec![
                State { label: "At rest", specimen: Specimen::RankLive },
                State { label: "Dragging", specimen: Specimen::Rank(Pose::Lifted { from: 1, to: 2 }) },
                State { label: "Arrow keys \u{2325}\u{2191} \u{2325}\u{2193}", specimen: Specimen::Rank(Pose::Keys { at: 1 }) },
            ],
            used_in: &[BLOCK_DOCUMENTS, TAKES_AND_VOTES],
            code: "crates/bridge-native/src/job_view/blocks/rank.rs",
            tokens: "accent, accent-faint, shadow-overlay, radius-md, h-row",
        },
        Component {
            name: "Plugin card",
            kind: Kind::Card,
            standing: Standing::Proposed { by: "Plugins", ago: "5h", changes_asked: false },
            minutes_ago: 300,
            face: Specimen::Page("Plugin card"),
            states: at_rest(Specimen::Page("Plugin card")),
            used_in: &[PLUGINS],
            code: "crates/bridge-native/src/job_view/blocks/cards.rs",
            tokens: "status-running, bg-raised, border-subtle, radius-lg",
        },
        Component {
            name: "Pull request card",
            kind: Kind::Card,
            standing: Standing::Library,
            minutes_ago: 1_440,
            face: Specimen::Page("Pull request card"),
            states: at_rest(Specimen::Page("Pull request card")),
            used_in: &[BLOCK_DOCUMENTS, REVIEWS],
            code: "crates/bridge-native/src/job_view/blocks/cards.rs",
            tokens: "step-advanced, bg-raised, border-subtle, radius-lg",
        },
        Component {
            name: "Chip",
            kind: Kind::Part,
            standing: Standing::Library,
            minutes_ago: 8_640,
            face: Specimen::Chip(ChipFace::Merged),
            states: vec![
                State { label: "Merged", specimen: Specimen::Chip(ChipFace::Merged) },
                State { label: "Running", specimen: Specimen::Chip(ChipFace::Running) },
                State { label: "Failed", specimen: Specimen::Chip(ChipFace::Failed) },
            ],
            used_in: &[JOB_LIST, REVIEWS, VITALS],
            code: "crates/bridge-native/src/parts/chip.rs",
            tokens: "text-2xs, weight-medium, border-width",
        },
        Component {
            name: "Button",
            kind: Kind::Part,
            standing: Standing::Library,
            minutes_ago: 10_080,
            face: Specimen::Button(ButtonFace::Primary),
            states: vec![
                State { label: "Primary", specimen: Specimen::Button(ButtonFace::Primary) },
                State { label: "Secondary", specimen: Specimen::Button(ButtonFace::Secondary) },
                State { label: "Off", specimen: Specimen::Button(ButtonFace::Off) },
            ],
            used_in: &[JOB_LIST, REVIEWS, TAKES_AND_VOTES],
            code: "crates/bridge-native/src/parts/button.rs",
            tokens: "accent, accent-hover, text-on-accent, h-control",
        },
        Component {
            name: "Table",
            kind: Kind::Block,
            standing: Standing::Library,
            minutes_ago: 4_320,
            face: Specimen::Page("Table"),
            states: at_rest(Specimen::Page("Table")),
            used_in: &[BLOCK_DOCUMENTS],
            code: "crates/bridge-native/src/job_view/blocks/table.rs",
            tokens: "border-default, text-sm, space-3",
        },
        Component {
            name: "Chart",
            kind: Kind::Block,
            standing: Standing::Library,
            minutes_ago: 2_880,
            face: Specimen::Page("Chart"),
            states: at_rest(Specimen::Page("Chart")),
            used_in: &[BLOCK_DOCUMENTS, VITALS],
            code: "crates/bridge-native/src/job_view/blocks/chart.rs",
            tokens: "accent, fg-muted, space-2",
        },
        Component {
            name: "Job card",
            kind: Kind::Card,
            standing: Standing::Library,
            minutes_ago: 2_000,
            face: Specimen::Page("Job card"),
            states: at_rest(Specimen::Page("Job card")),
            used_in: &[BLOCK_DOCUMENTS],
            code: "crates/bridge-native/src/job_view/blocks/cards.rs",
            tokens: "status-running, bg-sunken, radius-lg",
        },
    ]
}
