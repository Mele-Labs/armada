//! The Design place on fixtures: two components a Job proposed and six in the library, the rank block's rows, and the block
//! documents the cards draw (`fixtures/design-place.json`). `live.rs` holds what is read from Fleet.

use super::model::{ButtonFace, Change, ChipFace, Component, File, Kind, Specimen, Standing, State, Used};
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

fn block_documents() -> Used {
    used("block-documents", "Block documents")
}
fn takes_and_votes() -> Used {
    used("takes-and-votes", "Takes and votes")
}
fn plugins() -> Used {
    used("plugins", "Plugins")
}
fn reviews() -> Used {
    used("reviews", "Reviews")
}
fn job_list() -> Used {
    used("job-list-and-live-status", "Job list and live status")
}
fn vitals() -> Used {
    used("vitals", "Vitals")
}

fn used(slug: &str, title: &str) -> Used {
    Used { slug: slug.into(), title: title.into() }
}

fn file(path: &str, holds: &str) -> File {
    File { path: path.into(), holds: holds.into() }
}

fn change(number: u64, title: &str, job: &str, ago: &str) -> Change {
    Change { number, title: title.into(), job: job.into(), ago: ago.into(), repository: String::new(), manifest: String::new() }
}

fn state(label: &str, specimen: Specimen) -> State {
    State { label: label.into(), specimen }
}

fn tokens(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

fn proposed(by: &str, ago: &str) -> Standing {
    Standing::Proposed { by: by.into(), ago: ago.into(), changes_asked: false }
}

fn at_rest(specimen: Specimen) -> Vec<State> {
    vec![state("At rest", specimen)]
}

pub fn components() -> Vec<Component> {
    vec![
        Component {
            name: "Rank".into(),
            kind: Kind::Block,
            standing: proposed("Block documents", "2h"),
            minutes_ago: 120,
            face: Specimen::Rank(Pose::Rest),
            states: vec![
                state("At rest", Specimen::RankLive),
                state("Dragging", Specimen::Rank(Pose::Lifted { from: 1, to: 2 })),
                state("Arrow keys \u{2325}\u{2191} \u{2325}\u{2193}", Specimen::Rank(Pose::Keys { at: 1 })),
            ],
            used_in: vec![block_documents(), takes_and_votes()],
            files: vec![
                file("crates/bridge-native/src/job_view/blocks/rank.rs", "The block: its rows, the drag and the keys"),
                file("crates/bridge-native/src/job_view/blocks/rank_mock.rs", "The rows the walks draw it with"),
                file("crates/ipc/src/blocks/rank.rs", "The wire type: the rows a Job wrote, in order"),
            ],
            tokens: tokens(&["accent", "accent-faint", "shadow-overlay", "radius-md", "h-row"]),
            changes: vec![
                change(4347, "Plugin manifest with block resolvers", "Block documents", "2h"),
                change(4331, "Rank block keeps its order on the wire", "Block documents", "9h"),
                change(4318, "Drag a row with its grip", "Block documents", "1d"),
                change(4302, "Arrow keys move a ranked row", "Takes and votes", "2d"),
            ],
        },
        Component {
            name: "Plugin card".into(),
            kind: Kind::Card,
            standing: proposed("Plugins", "5h"),
            minutes_ago: 300,
            face: Specimen::Page("Plugin card".into()),
            states: at_rest(Specimen::Page("Plugin card".into())),
            used_in: vec![plugins()],
            files: vec![
                file("crates/bridge-native/src/job_view/blocks/cards.rs", "Every card block, this one among them"),
                file("crates/ipc/src/blocks.rs", "The block document's wire types"),
            ],
            tokens: tokens(&["status-running", "bg-raised", "border-subtle", "radius-lg"]),
            changes: vec![
                change(4339, "Plugin cards in the reader", "Plugins", "5h"),
                change(4322, "Card block draws its state band", "Block documents", "1d"),
                change(4297, "Cards wrap to the reader's width", "Block documents", "3d"),
            ],
        },
        Component {
            name: "Pull request card".into(),
            kind: Kind::Card,
            standing: Standing::Library,
            minutes_ago: 1_440,
            face: Specimen::Page("Pull request card".into()),
            states: at_rest(Specimen::Page("Pull request card".into())),
            used_in: vec![block_documents(), reviews()],
            files: vec![
                file("crates/bridge-native/src/job_view/blocks/cards.rs", "Every card block, this one among them"),
                file("crates/bridge-native/src/parts/chip.rs", "The state chip on its head"),
            ],
            tokens: tokens(&["step-advanced", "bg-raised", "border-subtle", "radius-lg"]),
            changes: vec![
                change(4301, "Pull request card shows its checks", "Reviews", "1d"),
                change(4284, "Pull request card names its Job", "Reviews", "4d"),
                change(4251, "Card head keeps one line", "Reviews", "8d"),
                change(4230, "Pull request card in the reader", "Reviews", "11d"),
            ],
        },
        Component {
            name: "Chip".into(),
            kind: Kind::Part,
            standing: Standing::Library,
            minutes_ago: 8_640,
            face: Specimen::Chip(ChipFace::Merged),
            states: vec![
                state("Merged", Specimen::Chip(ChipFace::Merged)),
                state("Running", Specimen::Chip(ChipFace::Running)),
                state("Failed", Specimen::Chip(ChipFace::Failed)),
                state("Queued", Specimen::Chip(ChipFace::Queued)),
                state("Held", Specimen::Chip(ChipFace::Held)),
            ],
            used_in: vec![job_list(), reviews(), vitals()],
            files: vec![
                file("crates/bridge-native/src/parts/chip.rs", "The pill: tint, hairline, glyph and word"),
                file("crates/bridge-native/src/job_view/band_card.rs", "The Job state chip, built on it"),
            ],
            tokens: tokens(&["step-advanced", "status-running", "status-completed-failed", "text-2xs", "weight-medium", "border-width"]),
            changes: vec![
                change(4288, "Chip takes a glyph before its word", "Job list and live status", "6d"),
                change(4260, "Chip tooltip names its state", "Job list and live status", "8d"),
                change(4237, "Held chip in the caution hue", "Job list and live status", "10d"),
            ],
        },
        Component {
            name: "Button".into(),
            kind: Kind::Part,
            standing: Standing::Library,
            minutes_ago: 10_080,
            face: Specimen::Button(ButtonFace::Primary),
            states: vec![
                state("Primary", Specimen::Button(ButtonFace::Primary)),
                state("Secondary", Specimen::Button(ButtonFace::Secondary)),
                state("Off", Specimen::Button(ButtonFace::Off)),
            ],
            used_in: vec![job_list(), reviews(), takes_and_votes()],
            files: vec![
                file("crates/bridge-native/src/parts/button.rs", "The kinds, the glyph and the off state"),
                file("crates/bridge-native/src/titlebar/parts.rs", "Btn, the button of the title bar and the places"),
            ],
            tokens: tokens(&["accent", "accent-hover", "text-on-accent", "h-control"]),
            changes: vec![
                change(4264, "Buttons keep their key hint", "Takes and votes", "7d"),
                change(4249, "Secondary button on the raised fill", "Takes and votes", "9d"),
                change(4215, "Buttons take a glyph", "Settings", "14d"),
            ],
        },
        Component {
            name: "Table".into(),
            kind: Kind::Block,
            standing: Standing::Library,
            minutes_ago: 4_320,
            face: Specimen::Page("Table".into()),
            states: at_rest(Specimen::Page("Table".into())),
            used_in: vec![block_documents()],
            files: vec![
                file("crates/bridge-native/src/job_view/blocks/table.rs", "Its columns and its rows"),
                file("crates/ipc/src/blocks.rs", "The block document's wire types"),
            ],
            tokens: tokens(&["border-default", "text-sm", "space-3"]),
            changes: vec![
                change(4270, "Table rows keep their columns", "Block documents", "3d"),
                change(4258, "Table header stays on scroll", "Block documents", "5d"),
                change(4233, "Table block on the wire", "Block documents", "10d"),
            ],
        },
        Component {
            name: "Chart".into(),
            kind: Kind::Block,
            standing: Standing::Library,
            minutes_ago: 2_880,
            face: Specimen::Page("Chart".into()),
            states: at_rest(Specimen::Page("Chart".into())),
            used_in: vec![block_documents(), vitals()],
            files: vec![
                file("crates/bridge-native/src/job_view/blocks/chart.rs", "Its axes, series and legend"),
                file("crates/ipc/src/blocks.rs", "The block document's wire types"),
            ],
            tokens: tokens(&["accent", "fg-muted", "space-2"]),
            changes: vec![
                change(4279, "Chart reads the vitals series", "Vitals", "2d"),
                change(4266, "Chart keeps its readout under the pointer", "Vitals", "4d"),
                change(4240, "Line chart in the thread", "Vitals", "9d"),
            ],
        },
        Component {
            name: "Job card".into(),
            kind: Kind::Card,
            standing: Standing::Library,
            minutes_ago: 2_000,
            face: Specimen::Page("Job card".into()),
            states: at_rest(Specimen::Page("Job card".into())),
            used_in: vec![block_documents()],
            files: vec![
                file("crates/bridge-native/src/job_view/blocks/cards.rs", "Every card block, this one among them"),
                file("crates/bridge-native/src/job_view/band_card.rs", "The Job state chip on its head"),
            ],
            tokens: tokens(&["status-running", "bg-sunken", "radius-lg"]),
            changes: vec![
                change(4295, "Job card drops its second line", "Job list and live status", "1d"),
                change(4283, "Job card shows its slot", "Job list and live status", "3d"),
                change(4259, "Job card in the list tab", "Job list and live status", "6d"),
            ],
        },
    ]
}
