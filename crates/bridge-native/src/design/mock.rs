//! The Design place on fixtures: two components a Job proposed and six in the library, the rank block's rows, and the block
//! documents the cards draw (`fixtures/design-place.json`). Nothing here is read from Fleet yet.

use super::model::{ButtonFace, Change, ChipFace, Component, File, Kind, Specimen, Standing, State, Used};
use crate::job_view::rank::{Item, Pose};

/// The scenario that opens the app on the Design place.
pub const SCENARIO: &str = "design-place";

/// Where this repository's pull requests are: a press on one under Changes opens its real page.
pub const PULLS: &str = "https://github.com/Mele-Labs/armada/pull";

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
            files: &[
                File { path: "crates/bridge-native/src/job_view/blocks/rank.rs", holds: "The block: its rows, the drag and the keys" },
                File { path: "crates/bridge-native/src/job_view/blocks/rank_mock.rs", holds: "The rows the walks draw it with" },
                File { path: "crates/ipc/src/blocks/rank.rs", holds: "The wire type: the rows a Job wrote, in order" },
            ],
            tokens: &["accent", "accent-faint", "shadow-overlay", "radius-md", "h-row"],
            changes: &[
                Change { number: 4347, title: "Plugin manifest with block resolvers", job: "Block documents", ago: "2h" },
                Change { number: 4331, title: "Rank block keeps its order on the wire", job: "Block documents", ago: "9h" },
                Change { number: 4318, title: "Drag a row with its grip", job: "Block documents", ago: "1d" },
                Change { number: 4302, title: "Arrow keys move a ranked row", job: "Takes and votes", ago: "2d" },
            ],
        },
        Component {
            name: "Plugin card",
            kind: Kind::Card,
            standing: Standing::Proposed { by: "Plugins", ago: "5h", changes_asked: false },
            minutes_ago: 300,
            face: Specimen::Page("Plugin card"),
            states: at_rest(Specimen::Page("Plugin card")),
            used_in: &[PLUGINS],
            files: &[
                File { path: "crates/bridge-native/src/job_view/blocks/cards.rs", holds: "Every card block, this one among them" },
                File { path: "crates/ipc/src/blocks.rs", holds: "The block document's wire types" },
            ],
            tokens: &["status-running", "bg-raised", "border-subtle", "radius-lg"],
            changes: &[
                Change { number: 4339, title: "Plugin cards in the reader", job: "Plugins", ago: "5h" },
                Change { number: 4322, title: "Card block draws its state band", job: "Block documents", ago: "1d" },
                Change { number: 4297, title: "Cards wrap to the reader's width", job: "Block documents", ago: "3d" },
            ],
        },
        Component {
            name: "Pull request card",
            kind: Kind::Card,
            standing: Standing::Library,
            minutes_ago: 1_440,
            face: Specimen::Page("Pull request card"),
            states: at_rest(Specimen::Page("Pull request card")),
            used_in: &[BLOCK_DOCUMENTS, REVIEWS],
            files: &[
                File { path: "crates/bridge-native/src/job_view/blocks/cards.rs", holds: "Every card block, this one among them" },
                File { path: "crates/bridge-native/src/parts/chip.rs", holds: "The state chip on its head" },
            ],
            tokens: &["step-advanced", "bg-raised", "border-subtle", "radius-lg"],
            changes: &[
                Change { number: 4301, title: "Pull request card shows its checks", job: "Reviews", ago: "1d" },
                Change { number: 4284, title: "Pull request card names its Job", job: "Reviews", ago: "4d" },
                Change { number: 4251, title: "Card head keeps one line", job: "Reviews", ago: "8d" },
                Change { number: 4230, title: "Pull request card in the reader", job: "Reviews", ago: "11d" },
            ],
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
                State { label: "Queued", specimen: Specimen::Chip(ChipFace::Queued) },
                State { label: "Held", specimen: Specimen::Chip(ChipFace::Held) },
            ],
            used_in: &[JOB_LIST, REVIEWS, VITALS],
            files: &[
                File { path: "crates/bridge-native/src/parts/chip.rs", holds: "The pill: tint, hairline, glyph and word" },
                File { path: "crates/bridge-native/src/job_view/band_card.rs", holds: "The Job state chip, built on it" },
            ],
            tokens: &["step-advanced", "status-running", "status-completed-failed", "text-2xs", "weight-medium", "border-width"],
            changes: &[
                Change { number: 4288, title: "Chip takes a glyph before its word", job: "Job list and live status", ago: "6d" },
                Change { number: 4260, title: "Chip tooltip names its state", job: "Job list and live status", ago: "8d" },
                Change { number: 4237, title: "Held chip in the caution hue", job: "Job list and live status", ago: "10d" },
            ],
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
            files: &[
                File { path: "crates/bridge-native/src/parts/button.rs", holds: "The kinds, the glyph and the off state" },
                File { path: "crates/bridge-native/src/titlebar/parts.rs", holds: "Btn, the button of the title bar and the places" },
            ],
            tokens: &["accent", "accent-hover", "text-on-accent", "h-control"],
            changes: &[
                Change { number: 4264, title: "Buttons keep their key hint", job: "Takes and votes", ago: "7d" },
                Change { number: 4249, title: "Secondary button on the raised fill", job: "Takes and votes", ago: "9d" },
                Change { number: 4215, title: "Buttons take a glyph", job: "Settings", ago: "14d" },
            ],
        },
        Component {
            name: "Table",
            kind: Kind::Block,
            standing: Standing::Library,
            minutes_ago: 4_320,
            face: Specimen::Page("Table"),
            states: at_rest(Specimen::Page("Table")),
            used_in: &[BLOCK_DOCUMENTS],
            files: &[
                File { path: "crates/bridge-native/src/job_view/blocks/table.rs", holds: "Its columns and its rows" },
                File { path: "crates/ipc/src/blocks.rs", holds: "The block document's wire types" },
            ],
            tokens: &["border-default", "text-sm", "space-3"],
            changes: &[
                Change { number: 4270, title: "Table rows keep their columns", job: "Block documents", ago: "3d" },
                Change { number: 4258, title: "Table header stays on scroll", job: "Block documents", ago: "5d" },
                Change { number: 4233, title: "Table block on the wire", job: "Block documents", ago: "10d" },
            ],
        },
        Component {
            name: "Chart",
            kind: Kind::Block,
            standing: Standing::Library,
            minutes_ago: 2_880,
            face: Specimen::Page("Chart"),
            states: at_rest(Specimen::Page("Chart")),
            used_in: &[BLOCK_DOCUMENTS, VITALS],
            files: &[
                File { path: "crates/bridge-native/src/job_view/blocks/chart.rs", holds: "Its axes, series and legend" },
                File { path: "crates/ipc/src/blocks.rs", holds: "The block document's wire types" },
            ],
            tokens: &["accent", "fg-muted", "space-2"],
            changes: &[
                Change { number: 4279, title: "Chart reads the vitals series", job: "Vitals", ago: "2d" },
                Change { number: 4266, title: "Chart keeps its readout under the pointer", job: "Vitals", ago: "4d" },
                Change { number: 4240, title: "Line chart in the thread", job: "Vitals", ago: "9d" },
            ],
        },
        Component {
            name: "Job card",
            kind: Kind::Card,
            standing: Standing::Library,
            minutes_ago: 2_000,
            face: Specimen::Page("Job card"),
            states: at_rest(Specimen::Page("Job card")),
            used_in: &[BLOCK_DOCUMENTS],
            files: &[
                File { path: "crates/bridge-native/src/job_view/blocks/cards.rs", holds: "Every card block, this one among them" },
                File { path: "crates/bridge-native/src/job_view/band_card.rs", holds: "The Job state chip on its head" },
            ],
            tokens: &["status-running", "bg-sunken", "radius-lg"],
            changes: &[
                Change { number: 4295, title: "Job card drops its second line", job: "Job list and live status", ago: "1d" },
                Change { number: 4283, title: "Job card shows its slot", job: "Job list and live status", ago: "3d" },
                Change { number: 4259, title: "Job card in the list tab", job: "Job list and live status", ago: "6d" },
            ],
        },
    ]
}
