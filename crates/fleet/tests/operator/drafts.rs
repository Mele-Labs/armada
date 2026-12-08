//! The claim, written before the code: **text the person should OK waits on him as a draft.** It is
//! a `draft:<row>` item under its title; approving, fixing or sending it back reaches the session as
//! his message, with the exact text to use or the note, and settles the row so it waits no more.
//! `crates/ipc/operations/propose_draft.toml`.

use std::sync::Arc;

use api::{HostedSessions, Refusal, Sessions};
use ipc::{
    AnswerWaiting, DismissWaiting, DraftHow, ProposeDraft, SessionRow, SessionVoice, ShowWindow, WaitingActKind,
    WaitingSource, WithdrawDraft,
};

use fleet_support::session_host::{rig_placing, Rig};

const TITLE: &str = "Description for #41";
const TEXT: &str = "Reads the draft row back as an item.";

fn proposed(id: &ipc::SessionId) -> ProposeDraft {
    ProposeDraft {
        title: format!("  {TITLE} "),
        text: format!("{TEXT}\n"),
        before: Some("Old description.".into()),
        session_id: Some(id.clone()),
        ..Default::default()
    }
}

fn the_draft(record: &ipc::SessionRecord) -> &ipc::WaitingItem {
    record
        .waiting_for
        .iter()
        .find(|one| one.source == WaitingSource::Draft)
        .unwrap_or_else(|| panic!("no draft waits: {:?}", record.waiting_for))
}

fn sent(rows: &[SessionRow]) -> Vec<String> {
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

fn settled(rows: &[SessionRow]) -> Option<ipc::DraftSettled> {
    rows.iter().find_map(|row| match row {
        SessionRow::Draft { settled, .. } => settled.clone(),
        _ => None,
    })
}

async fn drafting(rig: &Rig) -> (ipc::SessionId, String) {
    let id = rig.start().await;
    let record = rig.fleet.propose_draft(None, proposed(&id)).await.unwrap();
    let item = the_draft(&record).id.clone();
    (id, item)
}

fn answer(id: &ipc::SessionId, item: &str) -> AnswerWaiting {
    AnswerWaiting { session_id: id.clone(), item_id: item.to_string(), choice: None, text: None, mode: None, fixed: None, extras: Default::default() }
}

#[tokio::test]
async fn a_draft_with_no_title_or_no_text_is_refused_and_nothing_is_kept() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    for (title, text, named) in [("  ", TEXT, "title"), (TITLE, "\n ", "text")] {
        let blank = ProposeDraft { title: title.into(), text: text.into(), before: None, pull_request: None, session_id: Some(id.clone()), ..Default::default() };
        let Err(Refusal::Unacceptable(why)) = rig.fleet.propose_draft(None, blank).await else {
            panic!("a draft with a blank {named} is a 422")
        };
        assert_eq!(why.code, "fleet.draft_empty");
        assert!(why.message.contains(named), "the reason names the {named}: {}", why.message);
    }
    let rows = rig.rows(&id).await;
    assert!(!rows.iter().any(|row| matches!(row, SessionRow::Draft { .. })), "nothing kept: {rows:?}");
}

#[tokio::test]
async fn a_proposed_draft_waits_under_its_title_and_its_row_keeps_what_it_replaces() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let record = rig.fleet.propose_draft(None, proposed(&id)).await.unwrap();

    let item = the_draft(&record);
    assert!(item.id.starts_with("draft:"), "{}", item.id);
    assert_eq!(item.text, format!("Approve \"{TITLE}\"?"), "titled with the question Fleet words, naming the trimmed title");
    assert_eq!(item.options.iter().map(|one| one.label.as_str()).collect::<Vec<_>>(), ["Approve"]);
    let act = item.act.as_ref().expect("an act, so Needs you answers it in place");
    assert_eq!((act.kind, act.target.as_str()), (WaitingActKind::Answer, item.id.as_str()));

    let rows = rig.rows(&id).await;
    let row = item.id.strip_prefix("draft:").unwrap();
    assert!(
        rows.iter().any(|one| matches!(one,
            SessionRow::Draft { id, title, text, before: Some(before), settled: None, .. }
                if id == row && title == TITLE && text == TEXT && before == "Old description.")),
        "the thread keeps the draft: {rows:?}"
    );
}

#[tokio::test]
async fn approving_a_draft_tells_the_session_to_apply_it_as_written_and_it_waits_no_more() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let mut said = answer(&id, &item);
    said.choice = Some(0);
    let after = Arc::clone(&rig.fleet).answer_waiting(said).await.unwrap();
    assert!(after.waiting_for.iter().all(|one| one.source != WaitingSource::Draft), "settled: {:?}", after.waiting_for);

    let rows = rig.rows(&id).await;
    assert_eq!(sent(&rows).pop().unwrap(), format!("Approved: {TITLE}\nApply it as written."));
    let settled = settled(&rows).expect("the row says how it was settled");
    assert_eq!((settled.how, settled.words), (DraftHow::Approved, None));
}

#[tokio::test]
async fn fixing_a_draft_sends_the_exact_text_to_use_and_keeps_it_on_the_row() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let fixed = "Reads the draft row back as a waiting item.\n\n- one\n- two";
    let mut said = answer(&id, &item);
    said.fixed = Some(fixed.into());
    let after = Arc::clone(&rig.fleet).answer_waiting(said).await.unwrap();
    assert!(after.waiting_for.iter().all(|one| one.source != WaitingSource::Draft));

    let rows = rig.rows(&id).await;
    assert_eq!(
        sent(&rows).pop().unwrap(),
        format!("Approved with my fixes: {TITLE}\nUse exactly this text, as written:\n\n{fixed}")
    );
    let settled = settled(&rows).expect("settled");
    assert_eq!((settled.how, settled.words.as_deref()), (DraftHow::Fixed, Some(fixed)));
}

#[tokio::test]
async fn a_note_sends_a_draft_back_to_be_rewritten_and_proposed_again() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let mut blank = answer(&id, &item);
    blank.fixed = Some("  ".into());
    assert!(Arc::clone(&rig.fleet).answer_waiting(blank).await.is_err(), "a blank fix with nothing else");

    let mut said = answer(&id, &item);
    said.text = Some("Shorter, and say why.".into());
    Arc::clone(&rig.fleet).answer_waiting(said).await.unwrap();

    let rows = rig.rows(&id).await;
    assert_eq!(
        sent(&rows).pop().unwrap(),
        format!("Sent back: {TITLE}\nShorter, and say why.\nRewrite it and propose it again with propose_draft.")
    );
    let settled = settled(&rows).expect("settled");
    assert_eq!((settled.how, settled.words.as_deref()), (DraftHow::SentBack, Some("Shorter, and say why.")));
}

fn dismissed(id: &ipc::SessionId, item: &str, reason: Option<&str>) -> DismissWaiting {
    DismissWaiting { session_id: id.clone(), item_id: item.to_string(), reason: reason.map(str::to_string), misread: false }
}

#[tokio::test]
async fn dismissing_a_draft_withdraws_it_and_tells_the_session_why() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let after = Arc::clone(&rig.fleet)
        .dismiss_waiting(dismissed(&id, &item, Some(" The pull request was closed. ")))
        .await
        .unwrap();
    assert!(after.waiting_for.iter().all(|one| one.source != WaitingSource::Draft), "withdrawn: {:?}", after.waiting_for);

    let rows = rig.rows(&id).await;
    assert_eq!(
        sent(&rows).pop().unwrap(),
        format!("Withdrawn: {TITLE}\nDo not propose it again.\nThe pull request was closed.")
    );
    let settled = settled(&rows).expect("the row says how it was settled");
    assert_eq!((settled.how, settled.words.as_deref()), (DraftHow::Withdrawn, Some("The pull request was closed.")));
}

#[tokio::test]
async fn dismissing_a_draft_with_no_reason_sends_no_trailing_line() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    Arc::clone(&rig.fleet).dismiss_waiting(dismissed(&id, &item, Some("  "))).await.unwrap();

    let rows = rig.rows(&id).await;
    assert_eq!(sent(&rows).pop().unwrap(), format!("Withdrawn: {TITLE}\nDo not propose it again."));
    let settled = settled(&rows).expect("settled");
    assert_eq!((settled.how, settled.words), (DraftHow::Withdrawn, None));
}

fn withdrawing(id: &ipc::SessionId, draft: &str) -> WithdrawDraft {
    WithdrawDraft { draft: draft.to_string(), session_id: Some(id.clone()) }
}

#[tokio::test]
async fn withdrawing_its_own_open_draft_settles_it_and_tells_the_session_nothing() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let before = sent(&rig.rows(&id).await).len();

    let after = rig.fleet.withdraw_draft(None, withdrawing(&id, &format!(" {item} "))).await.unwrap();
    assert!(after.waiting_for.iter().all(|one| one.source != WaitingSource::Draft), "withdrawn: {:?}", after.waiting_for);

    let rows = rig.rows(&id).await;
    assert_eq!(sent(&rows).len(), before, "the job withdrew it, so it is told nothing");
    let settled = settled(&rows).expect("the row says how it was settled");
    assert_eq!((settled.how, settled.words), (DraftHow::Withdrawn, None));
}

#[tokio::test]
async fn the_bare_row_id_withdraws_a_draft_too() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let row = item.strip_prefix("draft:").unwrap();
    rig.fleet.withdraw_draft(None, withdrawing(&id, row)).await.unwrap();
    assert_eq!(settled(&rig.rows(&id).await).map(|one| one.how), Some(DraftHow::Withdrawn));
}

#[tokio::test]
async fn another_jobs_draft_a_settled_draft_or_an_unknown_id_is_refused_and_nothing_changes() {
    let rig = rig_placing(None);
    let (id, item) = drafting(&rig).await;
    let other = rig.start().await;

    for (who, draft, what) in [(&other, item.as_str(), "another job's draft"), (&id, "draft:nothing", "an unknown id")] {
        let Err(Refusal::Unacceptable(why)) = rig.fleet.withdraw_draft(None, withdrawing(who, draft)).await else {
            panic!("{what} is a 422")
        };
        assert_eq!(why.code, "fleet.draft_withdraw_not_open", "{what}");
    }
    assert!(settled(&rig.rows(&id).await).is_none(), "the draft is still open");
    assert!(rig.rows(&other).await.iter().all(|row| !matches!(row, SessionRow::Draft { .. })), "nothing on the other job");

    let mut approve = answer(&id, &item);
    approve.choice = Some(0);
    Arc::clone(&rig.fleet).answer_waiting(approve).await.unwrap();
    let Err(Refusal::Unacceptable(why)) = rig.fleet.withdraw_draft(None, withdrawing(&id, &item)).await else {
        panic!("a settled draft is a 422")
    };
    assert_eq!(why.code, "fleet.draft_withdraw_not_open");
    assert_eq!(settled(&rig.rows(&id).await).map(|one| one.how), Some(DraftHow::Approved), "it stays approved");
}

#[tokio::test]
async fn fixed_text_on_an_item_that_is_not_a_draft_is_refused_and_nothing_is_sent() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let record = rig
        .fleet
        .show_window(None, ShowWindow { url: "http://localhost:5173/".into(), title: Some("Findings".into()), session_id: Some(id.clone()), variations: Vec::new(), ..Default::default() })
        .await
        .unwrap();
    let walk = record.waiting_for.iter().find(|one| one.source == WaitingSource::Walk).expect("the walk waits").id.clone();
    let before = sent(&rig.rows(&id).await).len();

    let mut said = answer(&id, &walk);
    said.fixed = Some("my text".into());
    let Err(Refusal::Unacceptable(why)) = Arc::clone(&rig.fleet).answer_waiting(said).await else {
        panic!("fixed text is for a draft only")
    };
    assert_eq!(why.code, "fleet.fixed_not_a_draft");
    assert_eq!(sent(&rig.rows(&id).await).len(), before, "nothing sent");
}

/// A pull request description written as blocks: a heading, a paragraph, a list, code and a table.
fn as_blocks(id: &ipc::SessionId) -> ProposeDraft {
    let blocks = br#"[
        { "type": "heading", "text": "Summary" },
        { "type": "prose", "text": "Drafts are drawn as **blocks**." },
        { "id": "steps", "type": "list", "items": ["Reads `before`", "Keeps the diff"] },
        { "type": "code", "lang": "bash", "text": "armada check test ipc" },
        { "type": "table", "columns": ["Check", { "label": "Seconds", "kind": "number" }], "rows": [["ipc", "12"]] }
    ]"#;
    let blocks: Vec<ipc::blocks::RawJson> = ipc::decode("a draft's blocks", blocks).unwrap();
    ProposeDraft { title: TITLE.into(), blocks: Some(blocks), before: Some("Old description.".into()), session_id: Some(id.clone()), ..Default::default() }
}

const MARKDOWN: &str = "## Summary\n\nDrafts are drawn as **blocks**.\n\n- Reads `before`\n- Keeps the diff\n\n```bash\narmada check test ipc\n```\n\n| Check | Seconds |\n| --- | ---: |\n| ipc | 12 |";

#[tokio::test]
async fn a_draft_sent_as_blocks_keeps_them_and_hands_back_their_markdown_on_his_approve() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let record = rig.fleet.propose_draft(None, as_blocks(&id)).await.unwrap();
    let item = the_draft(&record).id.clone();
    let rows = rig.rows(&id).await;
    let kept = rows.iter().find_map(|row| match row {
        SessionRow::Draft { text, blocks: Some(blocks), before, .. } => Some((text.clone(), blocks.blocks().len(), blocks.blocks()[2].id.clone(), before.clone())),
        _ => None,
    });
    assert_eq!(kept, Some((MARKDOWN.to_string(), 5, Some("steps".to_string()), Some("Old description.".to_string()))), "the row keeps the blocks, and their Markdown as its text: {rows:?}");

    let mut said = answer(&id, &item);
    said.choice = Some(0);
    Arc::clone(&rig.fleet).answer_waiting(said).await.unwrap();
    let told = sent(&rig.rows(&id).await).pop().unwrap();
    assert_eq!(told, format!("Approved: {TITLE}\nApply it as written. Use exactly this text, the Markdown of your blocks:\n\n{MARKDOWN}"));
}

#[tokio::test]
async fn a_block_with_no_markdown_form_or_text_beside_blocks_is_refused_and_nothing_is_kept() {
    let rig = rig_placing(None);
    let id = rig.start().await;
    let chart: ipc::blocks::RawJson = ipc::decode("a chart", br#"{ "id": "burn", "type": "chart", "graph": "g1" }"#).unwrap();
    let mut with_chart = as_blocks(&id);
    with_chart.blocks.as_mut().unwrap().push(chart);
    let Err(Refusal::Unacceptable(why)) = rig.fleet.propose_draft(None, with_chart).await else { panic!("a chart in a draft is a 422") };
    assert_eq!(why.code, "fleet.draft_refused");
    assert!(why.message.contains("block `burn` (`blocks[5]`) is a chart block"), "named by its id: {}", why.message);

    let both = ProposeDraft { text: "Also words.".into(), ..as_blocks(&id) };
    let Err(Refusal::Unacceptable(why)) = rig.fleet.propose_draft(None, both).await else { panic!("text and blocks together is a 422") };
    assert!(why.message.contains("one of text"), "{}", why.message);
    let rows = rig.rows(&id).await;
    assert!(!rows.iter().any(|row| matches!(row, SessionRow::Draft { .. })), "nothing kept: {rows:?}");
}
