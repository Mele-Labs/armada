//! Mock data for an artifact of parts: what the mock Fleet serves in `JobArtifact.parts` and how it takes an answer.
//!
//! `open` holds one part of each kind in the order a Job adds them: words that ask, takes of three with the Job's
//! pick on the second, a drawing whose steps stand at different places, buttons and a page. `answered` is the same
//! artifact with every ask answered. `apply` is the mock's `answer_part`: it refuses what Fleet refuses, in the
//! sentences Fleet uses, so a refusal on a part's row can be walked.

use std::collections::BTreeMap;

use ipc::{
    AnswerPart, ArtifactBy, ArtifactFor, ArtifactForm, ArtifactPart, ArtifactRevision, ArtifactState, Instant, JobArtifact, PageAct, PagePress, PartAction, PartAnswer, PartContent, PartHow,
    PartState, PartTake, PressDid, VoteForm,
};

/// The Job the mock artifacts belong to, in the tool-rows scenario.
pub const JOB: &str = "tool-edit";
/// The artifact's id and title.
pub const ID: &str = "sketch:Step bar for Jobs";
pub const TITLE: &str = "Step bar for Jobs";
/// The page the page part holds, which the mock Fleet serves as its design page.
pub const PAGE: &str = "design";

fn at(minute: u32) -> Instant {
    Instant::carried(format!("2026-11-14T10:{minute:02}:00Z"))
}

/// A take's picture as a scene's JSON text: the boxes at their places, which the scene settles apart.
fn bar() -> String {
    r#"{"nodes":[{"id":"a","kind":"box","x":0,"y":0,"w":120,"h":40,"title":"Plan","color":"blue"},{"id":"b","kind":"box","x":160,"y":0,"w":120,"h":40,"title":"Build","color":"blue"},{"id":"c","kind":"box","x":320,"y":0,"w":120,"h":40,"title":"Land","color":"blue"}],"edges":[]}"#.into()
}

fn rail() -> String {
    r#"{"nodes":[{"id":"a","kind":"box","x":0,"y":0,"w":120,"h":40,"title":"Plan","color":"teal"},{"id":"b","kind":"box","x":0,"y":80,"w":120,"h":40,"title":"Build","color":"teal"},{"id":"c","kind":"box","x":0,"y":160,"w":120,"h":40,"title":"Land","color":"teal"}],"edges":[]}"#.into()
}

fn dots() -> String {
    r#"{"nodes":[{"id":"a","kind":"box","shape":"circle","x":0,"y":0,"w":48,"h":48,"color":"amber"},{"id":"b","kind":"box","shape":"circle","x":96,"y":0,"w":48,"h":48,"color":"amber"},{"id":"c","kind":"box","shape":"circle","x":192,"y":0,"w":48,"h":48,"color":"amber"}],"edges":[]}"#.into()
}

/// The drawing part's scene: four steps, each at a different place.
fn flow() -> String {
    r#"{"nodes":[{"id":"plan","kind":"box","x":0,"y":0,"w":130,"h":44,"title":"Plan","color":"green","state":"done"},{"id":"build","kind":"box","x":200,"y":0,"w":130,"h":44,"title":"Build","color":"blue","state":"running"},{"id":"walk","kind":"box","x":400,"y":0,"w":130,"h":44,"title":"Walk","color":"amber","state":"waiting"},{"id":"land","kind":"box","x":600,"y":0,"w":130,"h":44,"title":"Land","color":"grey","state":"checking"}],"edges":[{"id":"e1","from":"plan","to":"build"},{"id":"e2","from":"build","to":"walk"},{"id":"e3","from":"walk","to":"land"}]}"#.into()
}

fn part(id: &str, content: PartContent, asks: bool, minute: u32) -> ArtifactPart {
    ArtifactPart { id: id.into(), content, asks, state: PartState::Open, revision: 1, drawn: format!("{id}-1"), added: at(minute), answer: None, question: None }
}

fn take(id: &str, title: &str, scene: String) -> PartTake {
    PartTake { id: id.into(), title: title.into(), scene: Some(scene) }
}

/// The parts, in the order they were added. `answered` has every ask answered, as he would have.
fn parts(answered: bool) -> Vec<ArtifactPart> {
    let mut parts = vec![
        part("intro", PartContent::Words { text: "Each Job shows its workflow as steps under its title. Two ways to draw them, and a third that drops the words.".into() }, true, 0),
        part(
            "bar",
            PartContent::Takes {
                question: Some("Which step bar reads better?".into()),
                form: VoteForm::Pick,
                takes: vec![take("bar", "A \u{b7} Bar under the title", bar()), take("rail", "B \u{b7} Rail (Job's pick)", rail()), take("dots", "C \u{b7} Dots, set out in a row of three, a title long enough to run past a whole line of the strip and be cut after the second", dots())],
                parts: Vec::new(),
            },
            true,
            1,
        ),
        part("flow", PartContent::Drawing { scene: flow() }, answered, 2),
        part(
            "try",
            PartContent::Buttons {
                actions: vec![PartAction {
                    id: "try".into(),
                    act: PageAct::Message,
                    label: "Try it".into(),
                    item: Some("Try the rail on this Job now".into()),
                    brief: None,
                    repository: None,
                    ask: None,
                    option: None,
                }],
            },
            false,
            3,
        ),
        ArtifactPart { revision: 2, drawn: "2".into(), ..part(PAGE, PartContent::Page { path: PAGE.into() }, false, 4) },
    ];
    if answered {
        let done = |part: &mut ArtifactPart, state: PartState, answer: PartAnswer| {
            part.state = state;
            part.answer = Some(PartAnswer { at: Some(at(30)), ..answer });
        };
        done(&mut parts[0], PartState::Approved, PartAnswer { words: Some("Good, keep the title short.".into()), ..PartAnswer::default() });
        done(&mut parts[1], PartState::Picked, PartAnswer { take: Some("rail".into()), words: Some("Keep the step names.".into()), ..PartAnswer::default() });
        done(&mut parts[2], PartState::Approved, PartAnswer::default());
    }
    parts
}

/// The artifact as `get_job_artifacts` serves it, asking or settled.
pub fn artifact(answered: bool) -> JobArtifact {
    let parts = parts(answered);
    let kept = |number| ArtifactRevision { number, at: at(number), by: ArtifactBy::Agent, form: ArtifactForm::Draft };
    let press = PagePress { revision: 1, action: "try".into(), item: Some("Try the rail on this Job now".into()), act: PageAct::Message, at: at(31), did: PressDid::Sent };
    JobArtifact {
        id: ID.into(),
        title: TITLE.into(),
        form: ArtifactForm::Draft,
        revisions: vec![kept(1), kept(2)],
        state: if answered { ArtifactState::Approved } else { ArtifactState::Asking },
        words: None,
        item: (!answered).then(|| ID.into()),
        in_plan: None,
        archived: None,
        for_line: Some(ArtifactFor { text: Some("picks the step bar, and the PR text that ships it.".into()), links: Vec::new() }),
        presses: if answered { vec![press] } else { Vec::new() },
        votes: Vec::new(),
        seen: None,
        parts,
    }
}

/// The id and title of the Asides artifact: words for the owner, and two takes that are each a mock of several screens.
pub const ASIDES_ID: &str = "sketch:Asides";
pub const ASIDES_TITLE: &str = "Asides";

/// One screen of a take, as the HTML a `mock` node holds: a title bar, a list of rows and one action.
fn screen(id: &str, x: f64, y: f64, title: &str, rows: &[&str], action: &str) -> String {
    let rows: String = rows.iter().map(|row| format!("<li>{row}</li>")).collect();
    let html = format!("<div class=\\\"bar\\\">{title}</div><ul>{rows}</ul><div class=\\\"go\\\">{action}</div>");
    let css = "body{margin:0;font:14px sans-serif;background:#f4f1ea;color:#1c1b19}.bar{padding:14px 16px;font-weight:600;background:#e6e0d2}ul{list-style:none;margin:0;padding:8px 16px}li{padding:12px 0;border-bottom:1px solid #d8d1c0}.go{margin:16px;padding:10px;border-radius:8px;background:#2f6f5e;color:#fff;text-align:center}";
    format!(r#"{{"id":"{id}","kind":"mock","x":{x},"y":{y},"w":300,"title":"{title}","html":"{html}","css":"{css}"}}"#)
}

/// Take A: the thread, an aside opened from a message, and the aside kept beside it.
fn asides_beside() -> String {
    let nodes = [
        screen("a1", 0., 0., "Thread", &["The rail reads better", "Where does the aside go?", "Keep it short"], "Open an aside"),
        screen("a2", 380., 0., "Aside", &["Opened from the second message", "Its own short thread"], "Send"),
        screen("a3", 760., 0., "Kept", &["Aside on the second message", "Two replies"], "Back to the thread"),
    ];
    format!(r#"{{"nodes":[{}],"edges":[{{"id":"e1","from":"a1","to":"a2"}},{{"id":"e2","from":"a2","to":"a3"}}]}}"#, nodes.join(","))
}

/// Take B: the aside as a sheet over the thread, then folded to a line under the message.
fn asides_sheet() -> String {
    let nodes = [
        screen("b1", 0., 0., "Thread", &["The rail reads better", "Where does the aside go?", "Keep it short"], "Open an aside"),
        screen("b2", 380., 0., "Aside sheet", &["Opened over the thread", "Esc puts it away"], "Send"),
        screen("b3", 760., 0., "Folded", &["Where does the aside go?", "Aside: two replies"], "Open the aside"),
    ];
    format!(r#"{{"nodes":[{}],"edges":[{{"id":"e1","from":"b1","to":"b2"}},{{"id":"e2","from":"b2","to":"b3"}}]}}"#, nodes.join(","))
}

/// The Asides artifact: words that ask, and a vote between two takes.
pub fn asides() -> JobArtifact {
    let parts = vec![
        part("intro", PartContent::Words { text: "An aside is a short thread opened from one message. Two ways to draw it: beside the thread, or as a sheet over it.".into() }, true, 0),
        part(
            "way",
            PartContent::Takes {
                question: Some("Where does an aside open?".into()),
                form: VoteForm::Pick,
                takes: vec![take("beside", "A \u{b7} Beside the thread", asides_beside()), take("sheet", "B \u{b7} Sheet over the thread (Job's pick)", asides_sheet())],
                parts: Vec::new(),
            },
            true,
            1,
        ),
    ];
    let kept = |number| ArtifactRevision { number, at: at(number), by: ArtifactBy::Agent, form: ArtifactForm::Draft };
    JobArtifact {
        id: ASIDES_ID.into(),
        title: ASIDES_TITLE.into(),
        form: ArtifactForm::Draft,
        revisions: vec![kept(1)],
        state: ArtifactState::Asking,
        words: None,
        item: Some(ASIDES_ID.into()),
        in_plan: None,
        archived: None,
        for_line: Some(ArtifactFor { text: Some("picks where an aside opens, and the PR text that ships it.".into()), links: Vec::new() }),
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts,
    }
}

/// The Job and id of the `review-asks` takes: where the Features screen opens, three wireframes with the Job's pick second.
pub const FEATURES_JOB: &str = "mock-01";
pub const FEATURES_ID: &str = "sketch:Features place";

/// One box of a wireframe, grey unless it is the place the take puts Features.
fn wire_box(id: &str, x: u32, y: u32, w: u32, h: u32, title: &str, color: &str) -> String {
    format!(r#"{{"id":"{id}","kind":"box","x":{x},"y":{y},"w":{w},"h":{h},"title":"{title}","color":"{color}"}}"#)
}

fn wireframe(boxes: &[String]) -> String {
    format!(r#"{{"nodes":[{}],"edges":[]}}"#, boxes.join(","))
}

fn features_top_bar() -> String {
    wireframe(&[
        wire_box("jobs", 0, 0, 110, 40, "Jobs", "grey"),
        wire_box("features", 130, 0, 130, 40, "Features", "amber"),
        wire_box("usage", 280, 0, 110, 40, "Usage", "grey"),
        wire_box("list", 0, 80, 170, 200, "Feature list", "teal"),
        wire_box("page", 210, 80, 280, 200, "Feature page", "blue"),
    ])
}

fn features_sidebar() -> String {
    wireframe(&[
        wire_box("jobs", 0, 0, 130, 40, "Jobs", "grey"),
        wire_box("features", 0, 60, 130, 40, "Features", "amber"),
        wire_box("usage", 0, 120, 130, 40, "Usage", "grey"),
        wire_box("list", 170, 0, 140, 280, "Feature list", "teal"),
        wire_box("page", 350, 0, 160, 280, "Feature page", "blue"),
    ])
}

fn features_tab() -> String {
    wireframe(&[
        wire_box("jobs", 0, 0, 140, 280, "Job list", "grey"),
        wire_box("thread", 180, 0, 100, 40, "Thread", "grey"),
        wire_box("features", 300, 0, 120, 40, "Features", "amber"),
        wire_box("page", 180, 80, 320, 200, "This Job's features", "blue"),
    ])
}

/// The takes the `review-asks` takes ask stands for: one part, a pick of three places, with no words of its own.
pub fn features_place() -> JobArtifact {
    let takes = vec![
        take("sidebar", "In the sidebar", features_sidebar()),
        take("top-bar", "In the top bar (Job's pick)", features_top_bar()),
        take("tab", "As a tab in each Job", features_tab()),
    ];
    let parts = vec![part("place", PartContent::Takes { question: Some("Where should Features open?".into()), form: VoteForm::Pick, takes, parts: Vec::new() }, true, 0)];
    let kept = |number| ArtifactRevision { number, at: at(number), by: ArtifactBy::Agent, form: ArtifactForm::Draft };
    JobArtifact {
        id: FEATURES_ID.into(),
        title: "Features place".into(),
        form: ArtifactForm::Draft,
        revisions: vec![kept(1)],
        state: ArtifactState::Asking,
        words: None,
        item: Some("agent-place".into()),
        in_plan: None,
        archived: None,
        for_line: Some(ArtifactFor { text: Some("Features is a screen of its own, so it opens from where Jobs and Usage open.".into()), links: Vec::new() }),
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts,
    }
}

/// The `one-ask` takes: how a round of the quiz is laid out, two wireframes with the Job's pick first.
pub const ROUNDS_ID: &str = "sketch:Round layout";

fn rounds_one() -> String {
    wireframe(&[
        wire_box("head", 0, 0, 400, 36, "Round 2: Question 1", "grey"),
        wire_box("question", 0, 56, 400, 60, "Which file did the Job change first?", "blue"),
        wire_box("a1", 0, 136, 400, 36, "1  job_view/mod.rs", "amber"),
        wire_box("a2", 0, 184, 400, 36, "2  dock.rs", "grey"),
        wire_box("a3", 0, 232, 400, 36, "3  composer.rs", "grey"),
    ])
}

fn rounds_all() -> String {
    wireframe(&[
        wire_box("head", 0, 0, 400, 36, "Round 2", "grey"),
        wire_box("q1", 0, 56, 400, 36, "Question 1", "blue"),
        wire_box("q2", 0, 104, 400, 36, "Question 2", "blue"),
        wire_box("q3", 0, 152, 400, 36, "Question 3", "blue"),
        wire_box("send", 280, 232, 120, 36, "Send round", "amber"),
    ])
}

/// The takes the `one-ask` round layout asks: one question at a time, or every question of the round on one page.
pub fn round_layout() -> JobArtifact {
    let takes = vec![take("one", "One question at a time (Job's pick)", rounds_one()), take("all", "Every question on one page", rounds_all())];
    let parts = vec![part("layout", PartContent::Takes { question: Some("Which round layout reads better?".into()), form: VoteForm::Pick, takes, parts: Vec::new() }, true, 0)];
    let kept = |number| ArtifactRevision { number, at: Instant::carried("2026-11-30T09:10:00Z"), by: ArtifactBy::Agent, form: ArtifactForm::Draft };
    JobArtifact {
        id: ROUNDS_ID.into(),
        title: "Round layout".into(),
        form: ArtifactForm::Draft,
        revisions: vec![kept(1)],
        state: ArtifactState::Asking,
        words: None,
        item: Some("agent-rounds".into()),
        in_plan: None,
        archived: None,
        for_line: Some(ArtifactFor { text: Some("A round of the quiz, as it stands over the message box.".into()), links: Vec::new() }),
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts,
    }
}

/// The `needs-quiz-and-takes` takes, on the Job whose quiz round is open beside them: three marks for a chat row, the Job's pick first.
pub const CHAT_MARK_JOB: &str = "mock-02";
pub const CHAT_MARK_ID: &str = "sketch:Chat row mark";

/// Two chat rows as the HTML a `mock` node holds, each with the mark the take puts beside it and a short message.
fn chat_rows(marks: [&str; 2], css: &str) -> String {
    let rows = [("Fix the merge line", "The chip reads the last merge."), ("Quiet the notices", "Two clashes left to settle.")];
    let html: String = marks.iter().zip(rows).map(|(mark, (who, text))| format!("<div class='row'>{mark}<div><div class='who'>{who}</div><div class='text'>{text}</div></div></div>")).collect();
    let css = format!("body{{margin:0;font:14px -apple-system,sans-serif;background:#1d1b22;color:#ece9f2}}.row{{display:flex;gap:10px;align-items:center;padding:10px 14px}}.row+.row{{border-top:1px solid #2e2b36}}.who{{font-size:12px;color:#a39fb0}}.text{{font-size:14px}}{css}");
    format!(r#"{{"nodes":[{{"id":"rows","kind":"mock","x":0,"y":0,"w":340,"html":"{html}","css":"{css}"}}],"edges":[]}}"#)
}

/// A small two by two signal flag, in each Job's own pair of colours. The page takes no `style` attribute, so each colour is
/// a class of the sheet.
fn flag_rows() -> String {
    let flag = |one: &str, two: &str| format!("<span class='flag'><i class='{one}'></i><i class='{two}'></i><i class='{two}'></i><i class='{one}'></i></span>");
    chat_rows(
        [&flag("amber", "navy"), &flag("red", "white")],
        ".flag{display:grid;grid-template-columns:9px 9px;grid-template-rows:9px 9px;flex:none}.flag i{display:block}.amber{background:#e0a526}.navy{background:#2b4fa8}.red{background:#d23c3c}.white{background:#f2f2f2}",
    )
}

/// A tinted square with the agent type's glyph.
fn glyph_rows() -> String {
    let glyph = |kind: &str, mark: &str| format!("<span class='glyph {kind}'>{mark}</span>");
    chat_rows(
        [&glyph("writer", "&#9998;"), &glyph("judge", "&#9733;")],
        ".glyph{flex:none;width:26px;height:26px;border-radius:6px;display:flex;align-items:center;justify-content:center;font-size:15px}.writer{background:#1f4a46;color:#5fd4c4}.judge{background:#3a2f52;color:#b79cf2}",
    )
}

/// A round chip holding the Job's emoji.
fn emoji_rows() -> String {
    let chip = |mark: &str| format!("<span class='chip'>{mark}</span>");
    chat_rows([&chip("&#128640;"), &chip("&#127807;")], ".chip{flex:none;width:28px;height:28px;border-radius:50%;background:#2e2b36;display:flex;align-items:center;justify-content:center;font-size:16px}")
}

/// The takes `needs-quiz-and-takes` asks: which mark a chat row carries beside its avatar.
pub fn chat_mark() -> JobArtifact {
    let takes = vec![
        take("flag", "Signal flag per Job (Job's pick)", flag_rows()),
        take("glyph", "Coloured glyph per agent type", glyph_rows()),
        take("emoji", "Emoji per Job", emoji_rows()),
    ];
    let parts = vec![part("mark", PartContent::Takes { question: Some("Which mark reads best on a chat row?".into()), form: VoteForm::Pick, takes, parts: Vec::new() }, true, 0)];
    let kept = |number| ArtifactRevision { number, at: Instant::carried("2026-11-30T09:14:00Z"), by: ArtifactBy::Agent, form: ArtifactForm::Draft };
    JobArtifact {
        id: CHAT_MARK_ID.into(),
        title: "Chat row mark".into(),
        form: ArtifactForm::Draft,
        revisions: vec![kept(1)],
        state: ArtifactState::Asking,
        words: None,
        item: Some("agent-chat-mark".into()),
        in_plan: None,
        archived: None,
        for_line: Some(ArtifactFor { text: Some("Each row in the thread names who wrote it.".into()), links: Vec::new() }),
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts,
    }
}

/// The `score-takes` vote, on the same Job: keep or drop each named part of three sample documents, shaped as a Job's sample
/// blocks are. `cards` stands twice in the first take, and no take carries `code`.
pub const SCORE_ID: &str = "sketch:Sample documents";

/// A take's picture: one mock page of `html`, its parts named by `data-part`.
fn sample(html: &str) -> String {
    let css = "body{margin:0;padding:12px;font:14px sans-serif;background:#f6f5f2;color:#1c1b19}h1{margin:0 0 8px;font-size:16px}div{margin:6px 0;padding:8px;border:1px solid #d8d4ca;border-radius:6px;background:#fff}";
    serde_json::json!({"nodes": [{"id": "page", "kind": "mock", "x": 0, "y": 0, "w": 420, "html": html, "css": css}], "edges": []}).to_string()
}

/// The score vote: three takes, each a page of three or four named parts.
pub fn score_samples() -> JobArtifact {
    let takes = vec![
        take("review", "Design review", sample(r#"<h1 data-part="header">Design review</h1><div data-part="cards">Layout</div><div data-part="cards">Copy</div><div data-part="actions">Approve</div>"#)),
        take("incident", "Incident", sample(r#"<h1 data-part="header">Incident</h1><div data-part="timeline">10:02 Alert</div><div data-part="callout">Root cause found</div>"#)),
        take("weekly", "Weekly status", sample(r#"<h1 data-part="header">Weekly status</h1><div data-part="metrics">12 merged</div><div data-part="table">Owner, State</div><div data-part="actions">Share</div>"#)),
    ];
    let names = ["header", "cards", "timeline", "callout", "metrics", "table", "code", "actions"].map(str::to_string).to_vec();
    let parts = vec![part("samples", PartContent::Takes { question: Some("Which parts of each document stay?".into()), form: VoteForm::Score, takes, parts: names }, true, 0)];
    let kept = |number| ArtifactRevision { number, at: Instant::carried("2026-12-03T09:10:00Z"), by: ArtifactBy::Agent, form: ArtifactForm::Sketch };
    JobArtifact {
        id: SCORE_ID.into(),
        title: "Sample documents".into(),
        form: ArtifactForm::Sketch,
        revisions: vec![kept(1)],
        state: ArtifactState::Asking,
        words: None,
        item: Some("agent-samples".into()),
        in_plan: None,
        archived: None,
        for_line: Some(ArtifactFor { text: Some("The blocks a document is built from.".into()), links: Vec::new() }),
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts,
    }
}

/// The Job on `blocks-document` that owes documents to read.
const READS_JOB: &str = "plugin-manifest";

/// A block document only to read, as Fleet lists one: at its absolute path in Fleet's copy, a space in it, the artifact of
/// its one page part. Its card is older than the thread Bridge holds, so the thread has none.
pub const PAGE_ALONE: &str = "/Users/person/Library/Application Support/Armada/attachments/documents/plugin-manifest/.armada/documents/block-documents.json";

fn page_alone() -> JobArtifact {
    single(PAGE_ALONE, "Block documents: what was built and what is left", ArtifactForm::Page, &[50], part(PAGE_ALONE, PartContent::Page { path: PAGE_ALONE.into() }, false, 50), ArtifactState::Reading)
}

/// The Job whose artifacts of parts the mock serves: the review sheet's Job on `review-asks`, else the tool rows' Job.
pub fn holder() -> &'static str {
    if crate::mock::scenario_is("needs-quiz-and-takes") || crate::mock::scenario_is("score-takes") {
        CHAT_MARK_JOB
    } else if crate::mock::scenario_is("review-asks") || crate::mock::scenario_is("one-ask") {
        FEATURES_JOB
    } else if crate::mock::scenario_is("blocks-document") {
        READS_JOB
    } else {
        JOB
    }
}

/// What the artifact of parts reads as once its asks are in: asking while any is open, then sent back where any part
/// was, else approved. Fleet's own rule, which the mock repeats for the artifact it keeps.
pub fn state_of(parts: &[ArtifactPart]) -> ArtifactState {
    if parts.iter().any(ArtifactPart::is_open_ask) {
        return ArtifactState::Asking;
    }
    let answered: Vec<&ArtifactPart> = parts.iter().filter(|part| part.asks && !matches!(part.state, PartState::Open | PartState::Withdrawn | PartState::Dismissed)).collect();
    match (answered.is_empty(), answered.iter().any(|part| part.state == PartState::SentBack)) {
        (true, _) => ArtifactState::Reading,
        (false, true) => ArtifactState::SentBack,
        (false, false) => ArtifactState::Approved,
    }
}

/// The mock's `answer_part`: the part answered in place, or Fleet's refusal in Fleet's words.
pub fn apply(artifact: &mut JobArtifact, said: &AnswerPart) -> Result<(), String> {
    let ids: Vec<String> = artifact.parts.iter().map(|part| part.id.clone()).collect();
    let Some(part) = artifact.parts.iter_mut().find(|part| part.id == said.part) else {
        return Err(format!("`{}` holds no part `{}`. Parts it holds: {}", artifact.title, said.part, ids.join(", ")));
    };
    if !part.asks {
        return Err(format!("`{}` was not put to him: a part that only informs, or acts when pressed, has nothing to answer", part.id));
    }
    if part.state != PartState::Open {
        return Err(format!("`{}` was {} already", part.id, part.state.word().replace('_', " ")));
    }
    if part.drawn != said.drawn {
        return Err(format!("`{}` was put again since he read it: read the new one", part.id));
    }
    let words = said.words.as_deref().map(str::trim).filter(|words| !words.is_empty()).map(str::to_string);
    if said.how == PartHow::SentBack && words.is_none() {
        return Err("a part is sent back with a note saying what to change".into());
    }
    let takes = matches!(part.content, PartContent::Takes { .. });
    if (said.how == PartHow::Picked) != takes {
        return Err(if takes {
            "a takes part is answered by a vote, never an Approve or a note: send a pick, with how `picked` and the take he chose".into()
        } else {
            "only a takes part is answered with a pick. Words, a drawing and a page are approved or sent back".into()
        });
    }
    if let PartContent::Takes { form: VoteForm::Score, takes, parts, .. } = &part.content {
        if said.take.is_some() {
            return Err(format!("`{}` is a score vote, answered with `marks`, his keep or drop on its parts. `take` is for a pick vote", part.id));
        }
        if said.marks.is_empty() {
            return Err("a score vote is answered with his keep or drop on one or more of its parts: `marks`".into());
        }
        if let Some(wrong) = said.marks.iter().find(|mark| !takes.iter().any(|one| one.id == mark.take) || !parts.contains(&mark.part)) {
            return Err(format!("`{}` holds no take `{}` with a part `{}`", part.id, wrong.take, wrong.part));
        }
    } else if let PartContent::Takes { takes, .. } = &part.content {
        let Some(chosen) = said.take.as_deref() else { return Err("a pick names the take: `take`".into()) };
        if !takes.iter().any(|one| one.id == chosen) {
            return Err(format!("`{}` holds no take `{chosen}`. Takes it holds: {}", part.id, takes.iter().map(|one| one.id.as_str()).collect::<Vec<_>>().join(", ")));
        }
    }
    part.state = match said.how {
        PartHow::Approved => PartState::Approved,
        PartHow::SentBack => PartState::SentBack,
        PartHow::Picked => PartState::Picked,
    };
    part.answer = Some(PartAnswer { words, take: said.take.clone(), notes: BTreeMap::new(), at: Some(at(40)) });
    // Fleet keeps a score's marks as the artifact's vote, which Bridge draws back.
    let cast = matches!(part.content, PartContent::Takes { form: VoteForm::Score, .. }).then(|| ipc::VoteCast {
        revision: part.revision,
        vote: part.id.clone(),
        form: VoteForm::Score,
        result: ipc::VoteResult::Score { marks: said.marks.clone(), notes: BTreeMap::new() },
        at: at(40),
    });
    artifact.votes.extend(cast);
    artifact.state = state_of(&artifact.parts);
    artifact.item = (artifact.state == ArtifactState::Asking).then(|| artifact.id.clone());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(part: &str, drawn: &str, how: PartHow, take: Option<&str>, words: Option<&str>) -> AnswerPart {
        AnswerPart { session_id: ipc::SessionId::carried(JOB), artifact: ID.into(), part: part.into(), drawn: drawn.into(), how, take: take.map(str::to_string), words: words.map(str::to_string), notes: BTreeMap::new(), marks: Vec::new(), extras: Default::default() }
    }

    #[test]
    fn the_open_artifact_holds_one_part_of_each_kind_in_the_order_they_were_added() {
        let kept = artifact(false);
        let kinds: Vec<&str> = kept.parts.iter().map(|part| part.content.kind().word()).collect();
        assert_eq!(kinds, ["words", "takes", "drawing", "buttons", "page"]);
        assert!(kept.parts.windows(2).all(|pair| pair[0].added.as_str() < pair[1].added.as_str()));
        assert_eq!(kept.state, ArtifactState::Asking);
        assert_eq!(kept.parts.iter().filter(|part| part.is_open_ask()).count(), 2);
    }

    #[test]
    fn the_answered_artifact_has_no_ask_left_and_reads_approved() {
        let kept = artifact(true);
        assert!(kept.parts.iter().all(|part| !part.is_open_ask()));
        assert_eq!(kept.state, ArtifactState::Approved);
        assert_eq!(kept.item, None);
        assert_eq!(kept.presses.len(), 1, "the button was pressed");
    }

    #[test]
    fn the_artifact_settles_only_once_the_last_ask_is_answered() {
        let mut kept = artifact(false);
        apply(&mut kept, &said("bar", "bar-1", PartHow::Picked, Some("rail"), None)).unwrap();
        assert_eq!(kept.state, ArtifactState::Asking, "the words still ask");
        apply(&mut kept, &said("intro", "intro-1", PartHow::Approved, None, None)).unwrap();
        assert_eq!(kept.state, ArtifactState::Approved);
        assert_eq!(kept.item, None);
    }

    #[test]
    fn a_part_sent_back_settles_the_artifact_sent_back() {
        let mut kept = artifact(false);
        apply(&mut kept, &said("bar", "bar-1", PartHow::Picked, Some("bar"), None)).unwrap();
        apply(&mut kept, &said("intro", "intro-1", PartHow::SentBack, None, Some("Shorter."))).unwrap();
        assert_eq!(kept.state, ArtifactState::SentBack);
    }

    #[test]
    fn fleets_refusals_are_the_sentences_the_mock_gives() {
        let mut kept = artifact(false);
        let refused = |kept: &mut JobArtifact, said: AnswerPart| apply(kept, &said).unwrap_err();
        assert!(refused(&mut kept, said("bar", "bar-1", PartHow::Approved, None, None)).contains("send a pick"), "takes are a vote, never an Approve");
        assert!(refused(&mut kept, said("bar", "bar-1", PartHow::SentBack, None, Some("No."))).contains("send a pick"));
        assert!(refused(&mut kept, said("intro", "intro-1", PartHow::Picked, Some("rail"), None)).contains("only a takes part"));
        assert!(refused(&mut kept, said("intro", "intro-1", PartHow::SentBack, None, None)).contains("with a note"));
        assert!(refused(&mut kept, said("intro", "intro-0", PartHow::Approved, None, None)).contains("put again"));
        assert!(refused(&mut kept, said("try", "try-1", PartHow::Approved, None, None)).contains("not put to him"));
        assert!(refused(&mut kept, said("bar", "bar-1", PartHow::Picked, Some("nope"), None)).contains("holds no take"));
        assert!(refused(&mut kept, said("nope", "x", PartHow::Approved, None, None)).contains("holds no part"));
        assert_eq!(kept, artifact(false), "a refusal writes nothing");
    }

    #[test]
    fn every_take_and_the_drawing_read_as_scenes() {
        let kept = artifact(false);
        for part in &kept.parts {
            let scenes: Vec<&str> = match &part.content {
                PartContent::Takes { takes, .. } => takes.iter().filter_map(|one| one.scene.as_deref()).collect(),
                PartContent::Drawing { scene } => vec![scene.as_str()],
                _ => Vec::new(),
            };
            for text in scenes {
                let raw: ipc::RawScene = serde_json::from_str(text).expect("the scene is JSON");
                assert!(raw.scene().is_some(), "{} reads as a scene", part.id);
            }
        }
    }
}

/// Which artifact of parts the scenario named serves: the open one, or the one with every ask answered.
pub fn scenario() -> Option<bool> {
    if crate::mock::scenario_is("artifact-parts") {
        Some(false)
    } else if crate::mock::scenario_is("artifact-parts-answered") {
        Some(true)
    } else {
        None
    }
}

/// Whether the scenario is the folds': six artifacts kept among the thread's items, one answered, one sent back and redrawn,
/// one with no scene, one with a drawing, and a Job running a call.
pub fn folds() -> bool {
    crate::mock::scenario_is("artifact-folds")
}

/// The scene the prototype scenario saves, and the Jobs it binds.
const SCENE: &str = include_str!("../fixtures/prototype-scene.html");
const SCENE_JOBS: &str = include_str!("../fixtures/prototype-jobs.json");

/// The id of the prototype the mock Job saved.
pub const PROTOTYPE_ID: &str = "prototype:jobs-list";

/// A prototype the Job saved: one scene of two states over a list of Jobs, as `add_part` makes it.
pub fn prototype() -> JobArtifact {
    let scene = ipc::PrototypePart {
        scene: "jobs-list.html".into(),
        markup: SCENE.into(),
        fixtures: vec![ipc::SceneFixture { name: "prototype-jobs.json".into(), text: SCENE_JOBS.into() }],
        scene_state: None,
        trouble: None,
    };
    single(PROTOTYPE_ID, "Jobs list", ArtifactForm::Sketch, &[0], part("jobs-list", PartContent::Prototype(scene), true, 0), ArtifactState::Asking)
}

/// A prototype with the mistakes an agent makes: a token misspelt, a field that is not there, a glyph and a part that do not exist,
/// a fixture that is not the type it says, and a state nothing declares.
pub fn prototype_trouble() -> JobArtifact {
    let scene = ipc::PrototypePart {
        scene: "jobs-trouble.html".into(),
        markup: include_str!("../fixtures/prototype-trouble.html").into(),
        fixtures: vec![ipc::SceneFixture { name: "prototype-jobs.json".into(), text: SCENE_JOBS.into() }],
        scene_state: Some("detail".into()),
        trouble: Some("scenes/notes.txt could not be read".into()),
    };
    single("prototype:jobs-trouble", "Jobs list, with mistakes", ArtifactForm::Sketch, &[0], part("jobs-trouble", PartContent::Prototype(scene), false, 0), ArtifactState::Reading)
}

/// The artifacts the scenario's Job holds when it opens.
pub fn initial() -> Option<Vec<JobArtifact>> {
    if crate::mock::scenario_is("review-asks") {
        return Some(vec![features_place()]);
    }
    if crate::mock::scenario_is("one-ask") {
        return Some(vec![round_layout()]);
    }
    if crate::mock::scenario_is("needs-quiz-and-takes") {
        return Some(vec![chat_mark()]);
    }
    if crate::mock::scenario_is("score-takes") {
        return Some(vec![score_samples()]);
    }
    if crate::mock::scenario_is("artifact-asides") {
        return Some(vec![asides()]);
    }
    if crate::mock::scenario_is("prototype") {
        return Some(vec![prototype()]);
    }
    if crate::mock::scenario_is("blocks-document") {
        return Some(vec![page_alone()]);
    }
    if crate::mock::scenario_is("prototype-trouble") {
        return Some(vec![prototype_trouble()]);
    }
    match scenario() {
        Some(answered) => Some(vec![artifact(answered)]),
        None if folds() => Some(folded()),
        None => None,
    }
}

/// What he said of an older revision before this run, as the mock Fleet cannot say it: artifact, revision and his note on the send back.
pub fn earlier_verdicts() -> Vec<(&'static str, u32, &'static str)> {
    if folds() {
        vec![("draft:Merge line wording", 1, "Say which branch the line names, and keep it to one line.")]
    } else {
        Vec::new()
    }
}

/// One artifact that holds a single part, as the folds' scenario keeps them.
fn single(id: &str, title: &str, form: ArtifactForm, kept: &[u32], part: ArtifactPart, state: ArtifactState) -> JobArtifact {
    let revisions = kept.iter().enumerate().map(|(at, minute)| ArtifactRevision { number: at as u32 + 1, at: self::at(*minute), by: ArtifactBy::Agent, form }).collect();
    JobArtifact {
        id: id.into(),
        title: title.into(),
        form,
        revisions,
        state,
        words: None,
        item: (state == ArtifactState::Asking).then(|| id.into()),
        in_plan: None,
        archived: None,
        for_line: None,
        presses: Vec::new(),
        votes: Vec::new(),
        seen: None,
        parts: vec![part],
    }
}

fn words_part(id: &str, text: &str, revision: u32, minute: u32) -> ArtifactPart {
    ArtifactPart { revision, drawn: format!("{id}-{revision}"), ..part(id, PartContent::Words { text: text.into() }, true, minute) }
}

/// The folds' artifacts, oldest kept first, each at the minute its revision was kept: the thread's items stand between them.
fn folded() -> Vec<JobArtifact> {
    let mut names = single("draft:Branch names", "Branch names", ArtifactForm::Draft, &[5], words_part("names", "Name each branch for the Job that opened it: native/ and the topic.", 1, 5), ArtifactState::Approved);
    names.parts[0].state = PartState::Approved;
    names.parts[0].answer = Some(PartAnswer { words: Some("Good.".into()), at: Some(at(6)), ..PartAnswer::default() });
    let commit = single("draft:Commit words", "Commit words", ArtifactForm::Draft, &[12], words_part("commit", "A commit message says what the diff cannot: why the line moved, and what it fixes.", 1, 12), ArtifactState::Asking);
    let wording = single("draft:Merge line wording", "Merge line wording", ArtifactForm::Draft, &[15, 25], words_part("wording", "The merge line reads: Behind main by three commits.", 2, 25), ArtifactState::Asking);
    let title = single("draft:Page title", "Page title", ArtifactForm::Draft, &[36], words_part("title", "Name the page for what it answers: Which pages got a vote.", 1, 36), ArtifactState::Asking);
    let order = ArtifactPart {
        ..part(
            "order",
            PartContent::Takes {
                question: Some("Which goes out first?".into()),
                form: VoteForm::Pick,
                takes: ["A \u{b7} Dark mode first", "B \u{b7} Votes first (Job's pick)", "C \u{b7} Both together"]
                    .iter()
                    .enumerate()
                    .map(|(at, title)| PartTake { id: format!("t{at}"), title: (*title).into(), scene: None })
                    .collect(),
                parts: Vec::new(),
            },
            true,
            44,
        )
    };
    let rollout = single("sketch:Rollout order", "Rollout order", ArtifactForm::Sketch, &[44], order, ArtifactState::Asking);
    let flow = single("sketch:Step flow", "Step flow", ArtifactForm::Sketch, &[46], part("flow", PartContent::Drawing { scene: flow() }, true, 46), ArtifactState::Asking);
    vec![names, commit, wording, title, rollout, flow]
}

/// The Job sent a part back and drew it again: the part asks on its next revision, which the artifact keeps at `now`.
pub fn redraw(artifact: &mut JobArtifact, now: Instant) {
    let number = artifact.revisions.last().map_or(1, |last| last.number) + 1;
    for part in artifact.parts.iter_mut().filter(|part| part.state == PartState::SentBack) {
        part.revision += 1;
        part.drawn = format!("{}-{}", part.id, part.revision);
        part.state = PartState::Open;
        part.answer = None;
        if let PartContent::Words { text } = &mut part.content {
            *text = format!("Second pass. {text}");
        }
    }
    artifact.revisions.push(ArtifactRevision { number, at: now, by: ArtifactBy::Agent, form: artifact.form });
    artifact.state = ArtifactState::Asking;
    artifact.words = None;
    artifact.item = Some(artifact.id.clone());
}

/// The thread the folds' Job holds: what it said and did between the cards, at the minutes the cards were kept.
pub fn extend_thread(thread: &mut ipc::JobThread) {
    let rows = [
        r#"{"kind":"row","row":{"kind":"message","id":"f-1","at":"2026-11-14T10:01:00Z","from":{"kind":"agent"},"text":"Six questions came out of the page votes. I put each to you as its own card."}}"#,
        r#"{"kind":"calls","id":"f-2","names":["Read"],"rows":[{"kind":"tool","id":"f-2","at":"2026-11-14T10:08:00Z","text":"Read packages/components/src/PageVotes/page_votes.rs"}]}"#,
        r#"{"kind":"row","row":{"kind":"message","id":"f-3","at":"2026-11-14T10:20:00Z","from":{"kind":"agent"},"text":"The merge line wording needed one more pass, so it is back."}}"#,
        r#"{"kind":"calls","id":"f-4","names":["Edit"],"rows":[{"kind":"tool","id":"f-4","at":"2026-11-14T10:30:00Z","text":"Edit packages/components/src/MergeLine/MergeLine.tsx"}]}"#,
        r#"{"kind":"row","row":{"kind":"message","id":"f-5","at":"2026-11-14T10:41:00Z","from":{"kind":"agent"},"text":"Two more cards: the rollout order, and the step flow as a drawing."}}"#,
        r#"{"kind":"calls","id":"f-6","names":["Read"],"rows":[{"kind":"tool","id":"f-6","at":"2026-11-14T10:50:00Z","text":"Read crates/fleet/src/page_votes.rs"}]}"#,
    ];
    for row in rows {
        thread.items.push(ipc::decode::<ipc::ThreadItem>("a thread item", row.as_bytes()).expect("the mock's rows decode"));
    }
}
