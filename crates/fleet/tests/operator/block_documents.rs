//! The claim, written before the code: **a Job writes a document as blocks with `write_document`, whole or as a patch by
//! block id, and Fleet keeps each revision as a page's, answers the block ids alone, refuses a document that breaks a
//! rule naming its place, serves a revision as JSON, and reads each takes block as a vote.**
//! `crates/ipc/operations/write_document.toml`.

use std::sync::Arc;

use api::{HostedSessions, Margins, Sessions};
use ipc::{ArtifactForm, ArtifactState, CastPageVote, CommentMargin, MarginAnchor, MarginOn, SessionId, VoteResult, WriteDocument};

use fleet_support::page_actions::{a_job, sent};
use fleet_support::session_host::{rig_placing, Rig};

const FINDINGS: &str = r#"{"title":"Warm builds","kind":"findings","blocks":[
    {"id":"lead","type":"prose","size":"lead","text":"One warm build saves time."},
    {"type":"heading","text":"Numbers"},
    {"id":"runs","type":"table","columns":["Run","Seconds"],"rows":[["cold","90"],["warm","12"]]},
    {"id":"pick","type":"takes","question":"Which build runs first?","takes":[{"id":"warm","title":"Warm"},{"id":"cold","title":"Cold"}]}
]}"#;

/// `write_document` of `fields` for the Job `id`.
fn writing(id: &SessionId, fields: &str) -> WriteDocument {
    let body = format!(r#"{{"name":"warm","session_id":"{}",{fields}}}"#, id.as_str());
    ipc::decode("a document to write", body.as_bytes()).expect("a body that reads")
}

async fn write(rig: &Rig, id: &SessionId, fields: &str) -> Result<ipc::DocumentWritten, api::Refusal> {
    rig.fleet.write_document(None, writing(id, fields)).await
}

#[tokio::test]
async fn a_document_is_written_whole_then_patched_by_id_and_each_revision_is_kept() {
    let rig = rig_placing(None);
    let (id, _) = a_job(&rig).await;

    let first = write(&rig, &id, &format!(r#""document":{FINDINGS}"#)).await.expect("written");
    assert_eq!(first.path, rig.fleet.page_home(id.as_str(), "warm.json"));
    assert_eq!((first.revision, first.ids.as_slice()), (1, ["lead", "b1", "runs", "pick"].map(String::from).as_slice()));

    let patch = r#""patch":[{"op":"add","path":"/runs/rows/-","value":["hot","4"]},{"op":"replace","path":"/lead/text","value":"Warm builds save time."}],"changes":["Added the hot run"]"#;
    let second = write(&rig, &id, patch).await.expect("patched");
    assert_eq!((second.path.as_str(), second.revision), (first.path.as_str(), 2));
    // A patch that leaves the document as it is keeps nothing new.
    let same = r#""patch":[{"op":"replace","path":"/lead/text","value":"Warm builds save time."}],"changes":["Added the hot run"]"#;
    let again = write(&rig, &id, same).await.expect("patched");
    assert_eq!(again.revision, 2);

    let artifacts = rig.fleet.get_job_artifacts(id.clone()).await.expect("artifacts");
    let page = artifacts.iter().find(|one| one.id == first.path).expect("the document is an artifact");
    assert_eq!((page.form, page.title.as_str(), page.revisions.len()), (ArtifactForm::Page, "Warm builds", 2));

    let source = rig.fleet.get_artifact_page_source(id.clone(), first.path.clone(), Some(2)).await.expect("the revision");
    let kept = ipc::blocks::read_kept(source.as_bytes()).expect("the revision reads");
    assert_eq!(kept.changes, ["Added the hot run"]);
    assert!(source.contains("Warm builds save time.") && source.contains(r#"["hot","4"]"#), "{source}");
    let older = rig.fleet.get_artifact_page_source(id.clone(), first.path.clone(), Some(1)).await.expect("the first revision");
    assert!(older.contains("One warm build saves time."), "{older}");

    let sealed = rig.fleet.get_artifact_page(id.clone(), first.path.clone(), None).await.expect_err("no HTML to seal");
    assert_eq!(sealed.error().code, "fleet.page_is_blocks");
}

#[tokio::test]
async fn a_document_that_breaks_a_rule_is_refused_naming_its_place_and_keeps_nothing() {
    let rig = rig_placing(None);
    let (id, _) = a_job(&rig).await;

    let unknown = write(&rig, &id, r#""patch":[{"op":"remove","path":"/lead"}]"#).await.expect_err("no document to patch");
    assert_eq!(unknown.error().code, "fleet.document_unknown");

    write(&rig, &id, &format!(r#""document":{FINDINGS}"#)).await.expect("written");
    let refused = write(&rig, &id, r#""patch":[{"op":"add","path":"/runs/rows/-","value":["one cell"]},{"op":"remove","path":"/nope"}]"#).await.expect_err("refused");
    assert_eq!(refused.error().code, "fleet.document_refused");
    assert!(refused.error().message.contains("`patch[1]`"), "{}", refused.error().message);
    let refused = write(&rig, &id, r#""patch":[{"op":"add","path":"/runs/rows/-","value":["one cell"]}]"#).await.expect_err("refused");
    assert!(refused.error().message.contains("`blocks[2].rows[2]` has 1 cells"), "{}", refused.error().message);

    let artifacts = rig.fleet.get_job_artifacts(id.clone()).await.expect("artifacts");
    assert_eq!(artifacts.iter().find(|one| one.id.ends_with("warm.json")).map(|one| one.revisions.len()), Some(1));
}

#[tokio::test]
async fn a_review_puts_the_revision_to_him_and_a_takes_block_is_his_vote() {
    let rig = rig_placing(None);
    let (id, _) = a_job(&rig).await;
    let written = write(&rig, &id, &format!(r#""document":{FINDINGS},"review":true"#)).await.expect("written");

    let artifacts = rig.fleet.get_job_artifacts(id.clone()).await.expect("artifacts");
    let page = artifacts.iter().find(|one| one.id == written.path).expect("the document");
    assert_eq!(page.state, ArtifactState::Asking);

    let cast = CastPageVote {
        session_id: id.clone(),
        artifact: written.path.clone(),
        revision: 1,
        vote: "pick".into(),
        result: VoteResult::Pick { take: "cold".into(), notes: Default::default() },
    };
    Arc::clone(&rig.fleet).cast_page_vote(cast).await.expect("cast");
    let told = sent(&rig.rows(&id).await).pop();
    assert_eq!(told.as_deref(), Some("He voted on \"Which build runs first?\" in \"Warm builds\".\nPicked: Cold."));
}

const CARDS: &str = r#"{"title":"Warm builds","kind":"findings","blocks":[
    {"id":"lead","type":"prose","text":"One warm build saves time."},
    {"type":"heading","text":"Numbers"},
    {"id":"queue","type":"chart","spec":{"data":{"values":[{"second":1,"cars":1},{"second":2,"cars":0.6}]},"mark":{"type":"line"},"encoding":{"x":{"field":"second","type":"quantitative"},"y":{"field":"cars","type":"quantitative"}}}},
    {"id":"hot","type":"pr","ref":{"pr":4245},"snapshot":{"title":"Hot-patched dev window","state":"merged"}}
]}"#;

/// His note on `block` of the document `path`, on `quote`.
fn noted(id: &SessionId, path: &str, block: &str, quote: &str) -> CommentMargin {
    let anchor = MarginAnchor { quote: quote.into(), block: Some(block.into()), section: None, plan: None };
    CommentMargin { session_id: id.clone(), document: path.into(), on: MarginOn::Passage { anchor }, text: "Say which run this was.".into(), hold: true }
}

/// His note of 4 Dec: a note on a card's title, or on a whole chart, was marked gone the moment he kept it, since the
/// document holds no words for either. A note on a card or a chart stands while its block does.
#[tokio::test]
async fn a_note_on_a_card_title_or_a_whole_chart_stands_while_its_block_does() {
    let rig = rig_placing(None);
    let (id, _) = a_job(&rig).await;
    let written = write(&rig, &id, &format!(r#""document":{CARDS}"#)).await.expect("written");
    let fleet = || Arc::clone(&rig.fleet);

    let card = fleet().comment_margin(noted(&id, &written.path, "hot", "Hot-patched dev window")).await.expect("a note on the card's title");
    let one = card.threads.iter().find(|one| one.anchor.block.as_deref() == Some("hot")).expect("kept");
    assert_eq!((one.gone, one.anchor.section.as_deref()), (false, Some("Numbers")), "the card's note stands under its section");

    let chart = fleet().comment_margin(noted(&id, &written.path, "queue", "")).await.expect("a note on the whole chart");
    let one = chart.threads.iter().find(|one| one.anchor.block.as_deref() == Some("queue")).expect("kept");
    assert_eq!((one.gone, one.anchor.quote.as_str()), (false, ""), "the chart's note quotes nothing and stands");

    let empty = fleet().comment_margin(noted(&id, &written.path, "lead", "")).await.expect_err("prose has words to quote");
    assert_eq!(empty.error().code, "fleet.margin_empty");

    let patch = r#""patch":[{"op":"remove","path":"/hot"},{"op":"remove","path":"/queue"}]"#;
    write(&rig, &id, patch).await.expect("both blocks taken out");
    let after = fleet().get_margin_threads(ipc::GetMarginThreads { session_id: id.clone(), document: written.path.clone() }).await.expect("threads");
    assert!(after.threads.iter().all(|one| one.gone), "with their blocks gone, so are the notes: {:?}", after.threads);
}

const MARKED: &str = r#"{"title":"Warm builds","kind":"findings","blocks":[
    {"type":"heading","text":"Numbers"},
    {"id":"lead","type":"prose","text":"One **warm** build saves `time`, as [the runs](#runs) show."},
    {"id":"runs","type":"table","columns":["Run","Note"],"rows":[["cold","Run *after* the `warm` one"]]}
]}"#;

/// armada-nh4z: he selects words as the page draws them, with no Markdown in them. A note on words that cross
/// `**strong**`, `` `code` ``, `*emphasis*` or a link, in prose or a table cell, is on words the document holds.
#[tokio::test]
async fn a_note_on_words_across_inline_markdown_is_found() {
    let rig = rig_placing(None);
    let (id, _) = a_job(&rig).await;
    let written = write(&rig, &id, &format!(r#""document":{MARKED}"#)).await.expect("written");
    let fleet = || Arc::clone(&rig.fleet);

    let prose = fleet().comment_margin(noted(&id, &written.path, "lead", "warm build saves time, as the runs show")).await.expect("a note on the prose");
    let one = prose.threads.iter().find(|one| one.anchor.block.as_deref() == Some("lead")).expect("kept");
    assert_eq!((one.gone, one.anchor.section.as_deref()), (false, Some("Numbers")), "the note on prose stands: {one:?}");

    let cell = fleet().comment_margin(noted(&id, &written.path, "runs", "Run after the warm one")).await.expect("a note on the cell");
    let one = cell.threads.iter().find(|one| one.anchor.block.as_deref() == Some("runs")).expect("kept");
    assert!(!one.gone, "the note on the cell stands: {one:?}");
}
