//! The walk's To review, as `list_to_review` would answer it on `jobs-many`: two sub projects with a feature each, then
//! Neither. Each item names a Job of that scenario, and its `since` is set back from now so it reads as minutes ago.

use chrono::{Duration, Utc};
use ipc::{
    ArtifactPart, Instant, ItemForm, NeedsYouAct, NeedsYouDismiss, NeedsYouGlyph, NeedsYouGlyphKind, NeedsYouRow, OperatorRead, OperatorTag,
    PartContent, PartState, PartTake, SessionFeature, SessionId, ToReview, ToReviewAnswer, ToReviewCard, ToReviewGroup, ToReviewHead,
    ToReviewItem, ToReviewJob, ToReviewKind, ToReviewSubProject, VoteForm, WaitingOption, WaitingSource,
};

fn ago(minutes: i64) -> Instant {
    Instant::carried((Utc::now() - Duration::minutes(minutes)).to_rfc3339())
}

fn option(label: &str, cost: &str) -> WaitingOption {
    WaitingOption { label: label.into(), description: Some(cost.into()), picture: None }
}

fn row(id: &str, source: WaitingSource, text: &str, minutes: i64, glyph: NeedsYouGlyphKind, said: &str, act: NeedsYouAct) -> NeedsYouRow {
    NeedsYouRow { id: id.into(), source, text: text.into(), since: ago(minutes), glyph: NeedsYouGlyph { kind: glyph, said: said.into() }, act, dismiss: NeedsYouDismiss::Plain, on: None }
}

fn job(id: &str, title: &str) -> ToReviewJob {
    ToReviewJob { id: SessionId::carried(id), title: title.into() }
}

fn feature(slug: &str, title: &str, area: &str, area_title: &str, area_place: u32, place: u32) -> SessionFeature {
    SessionFeature { project: "armada".into(), slug: slug.into(), title: title.into(), area: area.into(), area_title: area_title.into(), area_place, place }
}

fn part(id: &str, content: PartContent) -> ArtifactPart {
    ArtifactPart { id: id.into(), content, asks: true, state: PartState::Open, revision: 1, drawn: format!("{id}-1"), added: ago(30), answer: None, question: None }
}

/// A Job's thread drawn as boxes, top to bottom: the tools row over the thread, under it, or both.
fn thread(head: bool, foot: bool) -> String {
    let mut nodes = Vec::new();
    if head {
        nodes.push(r#"{"id":"head","kind":"box","x":16,"y":12,"w":288,"h":40,"title":"Tools","color":"amber"}"#);
    }
    nodes.push(r#"{"id":"rows","kind":"box","x":16,"y":64,"w":288,"h":80,"title":"Thread","color":"blue"}"#);
    if foot {
        nodes.push(r#"{"id":"foot","kind":"box","x":16,"y":156,"w":288,"h":40,"title":"Tools","color":"amber"}"#);
    }
    format!(r#"{{"nodes":[{}],"edges":[]}}"#, nodes.join(","))
}

fn operator() -> OperatorTag {
    OperatorTag { project: "armada".into(), name: "Operator".into(), accent: None }
}

fn item(kind: ToReviewKind, row: NeedsYouRow, job: ToReviewJob, answer: ToReviewAnswer) -> ToReviewItem {
    ToReviewItem { kind, row, order: 1, why: String::new(), job, project: Some("armada".into()), operator: Some(operator()), sub_project: None, features: Vec::new(), answer, operator_read: None, form: None, read: None }
}

/// The list the walk opens on.
pub fn review() -> ToReview {
    let native = ToReviewSubProject { id: "sp-native".into(), name: "Native Bridge".into(), goal: "Every Classic screen runs in the native Bridge".into() };
    let pocket = ToReviewSubProject { id: "sp-pocket".into(), name: "Pocket".into(), goal: "Answer what waits on me from the phone".into() };
    let job_view = feature("job-view", "Job view", "bridge", "Bridge", 0, 2);
    let sign_in = feature("pocket-sign-in", "Sign in", "pocket", "Pocket", 1, 0);

    let width = item(
        ToReviewKind::Question,
        row(
            "list-width",
            WaitingSource::Agent,
            "Keep the Jobs list 280 points wide, or let it follow the window?",
            12,
            NeedsYouGlyphKind::Question,
            "A question",
            NeedsYouAct::Answer { options: vec![option("Keep 280", "Every walk was taken at 280"), option("Follow the window", "Wider rows on a large screen")], other: true },
        ),
        job("mock-02", "Native Bridge foundation"),
        ToReviewAnswer::AnswerWaiting,
    );
    let width = ToReviewItem {
        why: "The list's next step waits on it".into(),
        sub_project: Some(native.clone()),
        features: vec![job_view.clone()],
        operator_read: Some(OperatorRead { read: "Classic held 280, and you turned down a wider list on 9 Nov.".into(), pick: "Keep 280".into() }),
        ..width
    };

    let take = |id: &str, title: &str, head: bool, foot: bool| PartTake { id: id.into(), title: title.into(), scene: Some(thread(head, foot)) };
    let tools = item(
        ToReviewKind::Sketch,
        row(
            "sketch:Thread tools",
            WaitingSource::Sketch,
            "Where does the thread's tools row go?",
            25,
            NeedsYouGlyphKind::Sketch,
            "A sketch",
            NeedsYouAct::Answer { options: vec![option("Header", "Where Classic drew it"), option("Under the thread", "Beside the box"), option("Both", "Two ways in")], other: true },
        ),
        job("mock-03", "Move Bridge's thread rows into Fleet"),
        ToReviewAnswer::AnswerWaiting,
    );
    let tools = ToReviewItem {
        order: 2,
        sub_project: Some(native.clone()),
        features: vec![job_view.clone()],
        form: Some(ItemForm {
            artifact: "Thread tools".into(),
            part: part(
                "where",
                PartContent::Takes {
                    question: None,
                    form: VoteForm::Pick,
                    takes: vec![take("header", "Header (Job's pick)", true, false), take("under", "Under the thread", false, true), take("both", "Both", true, true)],
                    parts: Vec::new(),
                },
            ),
        }),
        ..tools
    };

    let tip = "4c1d2e9f0a7b3c58e21d6f4a9b0c7e3d1f2a5b6c";
    let sign = item(
        ToReviewKind::ReadyToTry,
        row("try:armada/pocket-sign-in", WaitingSource::ReadyToTry, "Sign in on the phone is ready to try", 8, NeedsYouGlyphKind::Waiting, "Ready to try", NeedsYouAct::None),
        job("mock-05", "Pocket sign-in on the phone"),
        ToReviewAnswer::AnswerReadyToTry { cards: vec![ToReviewCard { branch: "armada/pocket-sign-in".into(), tip: tip.into(), about: "Sign in with the code the Mac shows, then answer from the phone".into() }] },
    );
    let sign = ToReviewItem { sub_project: Some(pocket.clone()), features: vec![sign_in.clone()], ..sign };

    let clash = item(
        ToReviewKind::Clash,
        row(
            "clash:session.rs",
            WaitingSource::JobConflict,
            "Pocket sign-in and Checkout page loads twice both change session.rs",
            4,
            NeedsYouGlyphKind::Question,
            "Write clash",
            NeedsYouAct::Answer { options: vec![option("Pocket lands first", "Checkout rebases after, about 10 min"), option("Checkout lands first", "Pocket waits about 20 min")], other: false },
        ),
        job("mock-05", "Pocket sign-in on the phone"),
        ToReviewAnswer::AnswerWaiting,
    );
    let clash = ToReviewItem {
        order: 2,
        why: "Neither lands until one goes first".into(),
        sub_project: Some(pocket.clone()),
        features: vec![sign_in.clone()],
        operator_read: Some(OperatorRead { read: "Pocket's branch is ready to try. Checkout has two steps left.".into(), pick: "Pocket lands first".into() }),
        ..clash
    };

    let slots = item(
        ToReviewKind::Question,
        row(
            "turn:62",
            WaitingSource::Agent,
            "Rebase the slots behind main?",
            6,
            NeedsYouGlyphKind::Operator,
            "The Operator asks",
            NeedsYouAct::Answer { options: vec![option("Rebase them", "About 2 min each"), option("Leave them", "Their Jobs rebase on landing")], other: false },
        ),
        job("operator-armada", "Operator"),
        ToReviewAnswer::OperatorAnswer { id: "turn:62".into() },
    );
    let slots = ToReviewItem {
        operator: Some(operator()),
        form: Some(ItemForm {
            artifact: "Slots behind main".into(),
            part: part(
                "slots",
                PartContent::Table {
                    columns: vec!["Slot".into(), "Branch".into(), "Behind main".into()],
                    rows: vec![
                        vec!["slot-3".into(), "armada/pocket-wire".into(), "14 commits".into()],
                        vec!["slot-7".into(), "armada/to-review-form".into(), "6 commits".into()],
                        vec!["slot-11".into(), "armada/slot-meter".into(), "2 commits".into()],
                    ],
                },
            ),
        }),
        read: Some("None of them is building now.".into()),
        ..slots
    };

    let plan = item(
        ToReviewKind::Plan,
        row("plan", WaitingSource::Plan, "Split the docs index by area", 40, NeedsYouGlyphKind::Plan, "A plan", NeedsYouAct::OpenPlan),
        job("mock-04", "Audit the docs index"),
        ToReviewAnswer::AnswerItems,
    );
    let plan = ToReviewItem { why: "Its build step waits on your approval".into(), ..plan };

    ToReview {
        project: Some("armada".into()),
        groups: vec![
            ToReviewGroup { head: ToReviewHead::SubProject(native), items: vec![width, tools] },
            ToReviewGroup { head: ToReviewHead::SubProject(pocket), items: vec![sign, clash] },
            ToReviewGroup { head: ToReviewHead::Neither, items: vec![slots, plan] },
        ],
    }
}
