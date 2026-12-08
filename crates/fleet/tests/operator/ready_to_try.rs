//! A Job's offer for the preview is a Ready to try card in its thread: what the offer gave it, each of his
//! answers and what follows, and each state it settles in. `crates/ipc/operations/answer_ready_to_try.toml`.

use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use adapters::preview_check::{Broke, Compile, Compiler};
use api::{HostedSessions, Next, Refusal, Sessions};
use ipc::{
    AnswerReadyToTry, AnswerSketch, ArtifactForm, Instant, JobThreadRead, ListTerminals, NoteVerdict, OfferApproved, OfferPreview, PreviewOffered, PreviewState, PreviewStep,
    ReadyAnswer, ReadyState, SessionId, ShowSketch, SketchHow, StopSessionRun, ThreadItem, ThreadReadyToTry, TryReadyToTry, TryStep, TryStepState,
    WithdrawPreview,
};

use fleet_support::session_host::eventually;

use crate::build_notices::{a_rig, Rig};
use crate::preview_offering::{a_job_offering, a_previewable_repository, base, branch_with, built_on_main_holding, checked, code, holding, step};

const BRANCH: &str = "armada/one";

/// An offer of the Job's own branch with a look, and whatever else is given.
fn offered(session: &str) -> OfferPreview {
    OfferPreview {
        session_id: Some(SessionId::carried(session)),
        branch: None,
        about: Some("Keeps one thing".into()),
        look: Some("The card sits under the reply".into()),
        steps: Some(vec![step("Open the Job", None)]),
        approved: None,
        pictures: None,
        words: None,
        feature: None,
        tests: None,
    }
}

async fn offer(rig: &Rig, offer: OfferPreview) -> Result<PreviewOffered, Refusal> {
    let offered = Arc::clone(&rig.fleet).offer_preview(None, offer).await;
    checked(rig).await;
    offered
}

async fn cards(rig: &Rig, session: &str) -> Vec<ThreadReadyToTry> {
    rig.fleet.ready_cards_of(session).await
}

async fn card(rig: &Rig, session: &str, tip: &str) -> ThreadReadyToTry {
    cards(rig, session).await.into_iter().find(|one| one.tip == tip).expect("a card for that tip")
}

async fn answer(rig: &Rig, session: &str, tip: &str, answer: ReadyAnswer) -> Result<ThreadReadyToTry, Refusal> {
    let asked = AnswerReadyToTry { session_id: SessionId::carried(session), branch: BRANCH.into(), tip: tip.into(), answer };
    api::Commands::answer_ready_to_try(Arc::clone(&rig.fleet), asked).await
}

/// A Job holding the branch, offered once with a look and steps, and its tip.
async fn an_offered_job(rig: &Rig) -> (String, String) {
    a_previewable_repository(rig);
    let (session, tip) = a_job_offering(rig, BRANCH, "crates/x/one.rs", "1").await;
    offer(rig, offered(&session)).await.expect("offered");
    (session, tip)
}

/// A Job holding the branch, with the plan of `planned_on_his_approve` recorded before its offer: a card raised
/// before a gate opened closes none of it (armada-u25a).
async fn a_planned_offered_job(rig: &Rig) -> (String, String) {
    a_previewable_repository(rig);
    let (session, tip) = a_job_offering(rig, BRANCH, "crates/x/one.rs", "1").await;
    planned_on_his_approve(rig, &session).await;
    offer(rig, offered(&session)).await.expect("offered");
    (session, tip)
}

/// An instant `seconds` from Fleet's now.
fn from_now(rig: &Rig, seconds: i64) -> Instant {
    let now = rig.fleet.now().epoch_millis().expect("a clock");
    Instant::carried(&fleet::clock::rfc3339_utc(now + seconds * 1000))
}

#[tokio::test]
async fn an_offer_is_an_open_card_in_its_jobs_thread_at_the_offer() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);

    let one = card(&rig, &session, &tip).await;
    assert_eq!(one.id, format!("try:{BRANCH}@{tip}"));
    assert_eq!((one.state, one.in_build, one.verdict), (ReadyState::Open, true, None));
    assert_eq!((one.about.as_str(), one.look.as_deref(), one.steps.len()), ("Keeps one thing", Some("The card sits under the reply"), 1));
    assert_eq!(one.at, one.offered_at, "drawn at the offer");

    let thread = Arc::clone(&rig.fleet)
        .job_thread_served(JobThreadRead { session_id: SessionId::carried(session.as_str()), before: None, limit: None, upto: None })
        .await
        .expect("the thread");
    let drawn: Vec<&ThreadReadyToTry> = thread.items.iter().filter_map(|item| match item {
        ThreadItem::ReadyToTry(card) => Some(card),
        _ => None,
    }).collect();
    assert_eq!(drawn, [&one], "the thread draws the card");
}

#[tokio::test]
async fn keep_on_the_build_closes_the_first_open_you_approved_gate_as_looks_good_does() {
    let rig = a_rig();
    let (session, tip) = a_planned_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);
    crate::building::kept_in(&rig.support(), &fleet::kept_builds::fleet_label(), &[BRANCH], &[]);

    rig.fleet.keep_fleet_build_now().await.expect("kept");

    let facts = closed_gates(&rig, &session).await;
    assert_eq!(facts.iter().map(Option::is_some).collect::<Vec<_>>(), [true, false, false], "the first open you_approved gate and no other");
    assert!(facts[0].as_deref().is_some_and(|fact| fact.contains("Kept in your build")), "{facts:?}");
}

#[tokio::test]
async fn a_card_whose_tip_is_on_main_under_the_running_build_is_in_the_build() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    assert!(!card(&rig, &session, &tip).await.in_build, "no preview runs yet");

    built_on_main_holding(&rig, &tip);

    let one = card(&rig, &session, &tip).await;
    assert!(one.in_build, "the build stands on a main that holds the tip, though no list names the branch");
}

#[tokio::test]
async fn a_new_build_moves_the_cards_of_a_job_whose_branch_is_on_the_main_it_stands_on() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    rig.fleet.build_notes_published().await;

    built_on_main_holding(&rig, &tip);

    let moved = rig.fleet.build_notes_published().await;
    assert!(moved.contains(&session), "no note lists the branch, yet its card now reads in_build: {moved:?}");
}

#[tokio::test]
async fn an_offer_carries_his_words_its_pictures_and_what_he_approved_and_a_re_offer_keeps_them() {
    let rig = a_rig();
    a_previewable_repository(&rig);
    let (session, _) = a_job_offering(&rig, BRANCH, "crates/x/one.rs", "1").await;
    let cwd = rig.fleet.store().lock().await.session(&session).unwrap().expect("the Job").cwd;
    fs::create_dir_all(std::path::Path::new(&cwd).join("shots")).unwrap();
    fs::write(std::path::Path::new(&cwd).join("shots/built.png"), b"\x89PNG").unwrap();
    fs::write(std::path::Path::new(&cwd).join("shots/notes.txt"), "words").unwrap();
    let id = SessionId::carried(session.as_str());
    let drawing: ShowSketch = ipc::decode(
        "a sketch",
        format!(r#"{{"title":"Card","question":"Does this read right?","session_id":"{session}","scene":{{"nodes":[{{"id":"a","kind":"box","x":0,"y":0,"title":"Card"}}],"edges":[]}}}}"#).as_bytes(),
    )
    .unwrap();
    let shown = rig.fleet.show_sketch(None, drawing).await.expect("drawn");
    let drawn = shown.attachments.iter().find(|one| one.target == "sketch:Card").and_then(|one| one.detail.get("drawn")).cloned().expect("drawn");
    Arc::clone(&rig.fleet)
        .answer_sketch(AnswerSketch { session_id: id.clone(), sketch: "sketch:Card".into(), drawn, how: SketchHow::Approved, words: None, extras: Default::default() })
        .await
        .expect("approved");

    let with = |approved: Option<OfferApproved>, pictures: Option<Vec<String>>, words: Option<&str>| OfferPreview {
        approved,
        pictures,
        words: words.map(str::to_string),
        ..offered(&session)
    };
    let named = |artifact: &str, revision| Some(OfferApproved { artifact: artifact.into(), revision });
    assert_eq!(code(offer(&rig, with(named("sketch:Nothing", None), None, None)).await), "fleet.artifact_not_held");
    assert_eq!(code(offer(&rig, with(named("Card", Some(7)), None, None)).await), "fleet.preview_approved_revision_unknown");
    assert_eq!(code(offer(&rig, with(None, Some(vec!["shots/notes.txt".into()]), None)).await), "fleet.preview_pictures_invalid", "not a picture");
    assert_eq!(code(offer(&rig, with(None, Some(vec!["shots/gone.png".into()]), None)).await), "fleet.preview_pictures_invalid", "no such file");
    assert_eq!(code(offer(&rig, with(None, Some(vec!["shots/built.png".into(); 5]), None)).await), "fleet.preview_pictures_invalid", "five is one over");
    assert_eq!(code(offer(&rig, with(None, None, Some(&"x".repeat(2001)))).await), "fleet.preview_words_invalid");
    assert!(cards(&rig, &session).await.is_empty(), "a refused offer raises no card");

    let tip = offer(&rig, with(named("Card", None), Some(vec!["shots/built.png".into()]), Some("Put the shots first"))).await.expect("offered").tip;
    let one = card(&rig, &session, &tip).await;
    let approved = one.approved.clone().expect("what he approved");
    assert_eq!((approved.artifact.as_str(), approved.title.as_str(), approved.form, approved.revision), ("sketch:Card", "Card", ArtifactForm::Sketch, 1), "named by its title");
    assert!(approved.approved_at.is_some(), "when he approved it");
    let picture = format!("{cwd}/shots/built.png");
    assert_eq!((one.pictures.clone(), one.words.as_deref()), (vec![picture.clone()], Some("Put the shots first")));
    let read = rig.fleet.repository_file_served(id.clone(), picture).await.expect("the picture reads");
    assert!(matches!(read, ipc::RepositoryFile::Picture { .. }));

    let newer = branch_with(&rig, BRANCH, BRANCH, "crates/x/more.rs", "2");
    offer(&rig, offered(&session)).await.expect("offered again");
    let again = card(&rig, &session, &newer).await;
    assert_eq!((again.approved, again.pictures, again.words), (one.approved, one.pictures, one.words), "a re-offer that leaves them out keeps them");
    offer(&rig, with(None, Some(Vec::new()), Some(""))).await.expect("cleared");
    let cleared = card(&rig, &session, &newer).await;
    assert_eq!((cleared.pictures.len(), cleared.words), (0, None), "an empty list and empty words clear them");
}

#[tokio::test]
async fn looks_good_is_filed_once_as_a_decision_of_the_features_the_job_changed() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);
    let link = store::KeptFeatureLink {
        feature_id: "feature-1".into(),
        kind: store::feature_link_kind::JOB.into(),
        target: session.clone(),
        job: session.clone(),
        title: String::new(),
        gist: String::new(),
        gist_by: String::new(),
        state: String::new(),
        via: "trailer".into(),
        at: "2026-11-18T09:00:00.000Z".into(),
    };
    rig.fleet.store().lock().await.put_feature_link(&link).unwrap();

    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");
    let _ = answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await;

    let filed = rig.fleet.store().lock().await.feature_decisions("feature-1").unwrap();
    assert_eq!(filed.iter().map(|one| (one.question.as_str(), one.choice.as_str(), one.job.as_str())).collect::<Vec<_>>(), [("Keeps one thing", "Looks good", session.as_str())]);
}

#[tokio::test]
async fn looks_good_keeps_the_verdict_tells_the_job_to_land_and_answers_the_card() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);

    let answered = answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");

    assert_eq!((answered.state, answered.verdict, answered.skipped), (ReadyState::Answered, Some(NoteVerdict::Good), false));
    let note = rig.fleet.build_notes_read().await.notes.into_iter().next().expect("the note");
    assert_eq!((note.looked_at, note.verdict), (true, Some(NoteVerdict::Good)), "the note says what the card says");
    let told = rig.thread_of(&session).await;
    assert_eq!(
        told.last().map(String::as_str),
        Some(format!("The owner tried {BRANCH} at {} in his preview and says it looks good: \"Keeps one thing\". Land it.", &tip[..7]).as_str())
    );
    let again = answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await;
    assert_eq!((code(again), rig.thread_of(&session).await.len()), ("fleet.ready_to_try_settled".to_string(), told.len()), "an answered card takes no other");
}

#[tokio::test]
async fn skip_answers_the_card_closes_the_first_you_approved_gate_and_tells_the_job_he_skipped_the_preview() {
    let rig = a_rig();
    let (session, tip) = a_planned_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);

    let answered = answer(&rig, &session, &tip, ReadyAnswer::Skip).await.expect("answered");

    assert_eq!((answered.state, answered.verdict), (ReadyState::Answered, Some(NoteVerdict::Good)), "the card is settled as Looks good settles it");
    assert!(answered.skipped, "the card says he skipped");
    let reloaded = card(&rig, &session, &tip).await;
    assert_eq!((reloaded.verdict, reloaded.skipped), (Some(NoteVerdict::Good), true), "a card read again still says Skipped, with the verdict good");
    let facts = closed_gates(&rig, &session).await;
    assert_eq!(facts.iter().map(Option::is_some).collect::<Vec<_>>(), [true, false, false], "the first open you_approved gate and no other");
    assert!(facts[0].as_deref().is_some_and(|fact| fact.contains("skipped") && fact.contains("Keeps one thing")), "the gate says he skipped: {facts:?}");
    let told = rig.thread_of(&session).await;
    let last = told.last().map(String::as_str).expect("the Job was told");
    assert!(last.contains("skipped the preview") && last.contains("Land it") && !last.contains("tried"), "{last}");
    assert!(answer(&rig, &session, &tip, ReadyAnswer::Skip).await.is_err(), "an answered card takes no other");
}

/// Two groups gated `you_approved` around one that is not, so the first open gate is told from the next.
pub(super) async fn planned_on_his_approve(rig: &Rig, session: &str) {
    let gated = |title: &str, gate| ipc::PlanGroupInput {
        gate,
        ..fleet_support::session_plan::group(None, title, "rust-engineer", &["crates/fleet"], &[(None, &format!("Do {title}"))])
    };
    let groups = vec![gated("Walk", ipc::PlanGate::YouApproved), gated("Build", ipc::PlanGate::None), gated("Sign off", ipc::PlanGate::YouApproved)];
    rig.fleet.record_plan(None, fleet_support::session_plan::plan(&SessionId::carried(session), groups), false).await.expect("recorded");
    // The clock reads milliseconds: let the answer land after the plan.
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
}

pub(super) async fn closed_gates(rig: &Rig, session: &str) -> Vec<Option<String>> {
    let record = Arc::clone(&rig.fleet).get_session(SessionId::carried(session)).await.expect("the Job").session;
    record.plan.expect("a plan").groups.iter().map(|group| group.gate_closed.as_ref().map(|one| one.fact.clone())).collect()
}

#[tokio::test]
async fn looks_good_on_a_card_closes_the_first_open_you_approved_gate_once_and_the_next_card_the_next() {
    let rig = a_rig();
    let (session, tip) = a_planned_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);
    assert!(rig.fleet.gates_kept(&session).await.is_empty(), "nothing is approved yet");

    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");

    // The answer sweeps the gates itself: no row of the Job moved for the keeper to hear.
    let facts = closed_gates(&rig, &session).await;
    assert_eq!(facts.iter().map(Option::is_some).collect::<Vec<_>>(), [true, false, false], "the first open you_approved gate, in plan order, and no other");
    assert!(facts[0].as_deref().is_some_and(|fact| fact.contains("Keeps one thing")), "{facts:?}");
    assert!(rig.fleet.gates_kept(&session).await.is_empty(), "one answer closes one gate, once");

    let newer = branch_with(&rig, BRANCH, BRANCH, "crates/x/more.rs", "2");
    offer(&rig, offered(&session)).await.expect("offered again");
    holding(&rig, &[(BRANCH, &newer)]);
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    answer(&rig, &session, &newer, ReadyAnswer::LooksGood).await.expect("answered");
    let next = closed_gates(&rig, &session).await;
    assert_eq!(next.iter().map(Option::is_some).collect::<Vec<_>>(), [true, false, true], "the next card closes the next gate");
}

/// The rounds each group of the Job's plan reads.
async fn rounds_of(rig: &Rig, session: &str) -> Vec<u32> {
    let record = Arc::clone(&rig.fleet).get_session(SessionId::carried(session)).await.expect("the Job").session;
    record.plan.expect("a plan").groups.iter().map(|group| group.rounds).collect()
}

/// A plan of groups each given a gate and whether the gate is the preview.
async fn planned_with_previews(rig: &Rig, session: &str, groups: &[(&str, ipc::PlanGate, bool)]) {
    let groups = groups
        .iter()
        .map(|(title, gate, preview)| ipc::PlanGroupInput {
            gate: *gate,
            preview: *preview,
            ..fleet_support::session_plan::group(None, title, "rust-engineer", &["crates/fleet"], &[(None, &format!("Do {title}"))])
        })
        .collect();
    rig.fleet.record_plan(None, fleet_support::session_plan::plan(&SessionId::carried(session), groups), false).await.expect("recorded");
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;
}

#[tokio::test]
async fn an_offer_is_a_round_of_the_first_open_preview_group_and_of_no_other() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);
    let you = ipc::PlanGate::YouApproved;
    planned_with_previews(&rig, &session, &[("Walk", you, true), ("Build", ipc::PlanGate::None, false), ("Sign off", you, true)]).await;
    assert_eq!(rounds_of(&rig, &session).await, [0, 0, 0], "the offer made before the plan is no round of it");

    offer(&rig, offered(&session)).await.expect("offered again");
    offer(&rig, offered(&session)).await.expect("offered once more");
    assert_eq!(rounds_of(&rig, &session).await, [2, 0, 0], "each accepted offer counts against the first open gate");

    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");
    let newer = branch_with(&rig, BRANCH, BRANCH, "crates/x/more.rs", "2");
    offer(&rig, offered(&session)).await.expect("offered for the next stop");
    holding(&rig, &[(BRANCH, &newer)]);
    assert_eq!(rounds_of(&rig, &session).await, [2, 0, 1], "the closed group keeps its count and the next stop starts its own");
}

#[tokio::test]
async fn an_offer_made_while_the_first_open_gate_is_not_a_preview_counts_for_no_group() {
    let rig = a_rig();
    let (session, _) = an_offered_job(&rig).await;
    let you = ipc::PlanGate::YouApproved;
    planned_with_previews(&rig, &session, &[("Approve", you, false), ("Sign off", you, true)]).await;

    offer(&rig, offered(&session)).await.expect("offered again");

    assert_eq!(rounds_of(&rig, &session).await, [0, 0]);
}

#[tokio::test]
async fn needs_rework_and_a_reminder_on_a_card_close_no_you_approved_gate() {
    let rig = a_rig();
    let (session, tip) = a_planned_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);

    answer(&rig, &session, &tip, ReadyAnswer::Remind { until: from_now(&rig, 3600) }).await.expect("later");
    answer(&rig, &session, &tip, ReadyAnswer::NeedsRework { words: "Move the card".into() }).await.expect("rework");

    assert!(rig.fleet.gates_kept(&session).await.is_empty());
    assert_eq!(closed_gates(&rig, &session).await, [None, None, None]);
}

#[tokio::test]
async fn a_looks_good_given_before_the_plan_closes_no_you_approved_gate() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    holding(&rig, &[(BRANCH, &tip)]);
    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");
    tokio::time::sleep(std::time::Duration::from_millis(5)).await;

    planned_on_his_approve(&rig, &session).await;

    assert!(rig.fleet.gates_kept(&session).await.is_empty(), "what he approved before there was a plan is not its gate's");
}

#[tokio::test]
async fn needs_rework_sends_his_words_and_keeps_the_verdict_and_empty_words_change_nothing() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    let before = rig.thread_of(&session).await.len();

    let empty = answer(&rig, &session, &tip, ReadyAnswer::NeedsRework { words: " \n".into() }).await;
    assert_eq!(code(empty), "fleet.build_note_words_empty");
    assert_eq!((card(&rig, &session, &tip).await.state, rig.thread_of(&session).await.len()), (ReadyState::Open, before), "nothing changed");

    let answered = answer(&rig, &session, &tip, ReadyAnswer::NeedsRework { words: "The pictures are too small".into() }).await.expect("answered");

    assert_eq!((answered.state, answered.verdict), (ReadyState::Answered, Some(NoteVerdict::NeedsWork)));
    assert_eq!(
        rig.thread_of(&session).await.last().map(String::as_str),
        Some("On your preview note \"Keeps one thing\": The pictures are too small"),
        "his words reach the Job as send_build_note_feedback sends them"
    );
}

#[tokio::test]
async fn remind_puts_the_card_off_until_its_time_and_it_comes_back_drawn_then() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;

    assert_eq!(code(answer(&rig, &session, &tip, ReadyAnswer::Remind { until: from_now(&rig, -60) }).await), "fleet.ready_to_try_remind_past");
    assert_eq!(code(answer(&rig, &session, &tip, ReadyAnswer::Remind { until: Instant::carried("tomorrow") }).await), "fleet.ready_to_try_remind_past");

    let until = from_now(&rig, 3600);
    let later = answer(&rig, &session, &tip, ReadyAnswer::Remind { until: until.clone() }).await.expect("put off");
    assert_eq!((later.state, later.later_until.as_ref(), later.verdict), (ReadyState::Later, Some(&until), None));
    rig.fleet.ready_cards_come_back().await;
    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Later, "not before its time");

    // Its time comes: the reminder is kept at an instant that has passed.
    let came = from_now(&rig, -1);
    rig.fleet.store().lock().await.keep_build_note_later(BRANCH, &tip, came.as_str()).unwrap();
    rig.fleet.ready_cards_come_back().await;

    let back = card(&rig, &session, &tip).await;
    assert_eq!((back.state, back.later_until, &back.at), (ReadyState::Open, None, &came), "open again, drawn when it came back");
    assert!(back.at > back.offered_at);
    let looked = answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("a card that came back is answered");
    assert_eq!((looked.state, &looked.at), (ReadyState::Answered, &came), "it stays where it came back");
}

#[tokio::test]
async fn a_withdrawn_offer_withdraws_its_card_and_an_offer_made_again_opens_it() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;

    Arc::clone(&rig.fleet).withdraw_preview(None, WithdrawPreview { session_id: Some(SessionId::carried(session.as_str())), branch: None }).await.expect("withdrawn");

    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Withdrawn);
    let refused = answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect_err("withdrawn");
    assert_eq!((refused.status(), refused.error().code.as_str()), (409, "fleet.ready_to_try_settled"));

    offer(&rig, offered(&session)).await.expect("offered again");
    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Open, "the same tip offered again stands");
}

#[tokio::test]
async fn a_new_tip_replaces_the_card_before_it_and_an_unknown_card_is_not_found() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    let newer = branch_with(&rig, BRANCH, BRANCH, "crates/x/more.rs", "2");

    offer(&rig, offered(&session)).await.expect("offered again");

    let states: Vec<(String, ReadyState)> = cards(&rig, &session).await.into_iter().map(|one| (one.tip, one.state)).collect();
    assert_eq!(states, [(tip.clone(), ReadyState::Replaced), (newer.clone(), ReadyState::Open)]);
    assert_eq!(code(answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await), "fleet.ready_to_try_settled");
    let unknown = answer(&rig, &session, &"0".repeat(40), ReadyAnswer::LooksGood).await.expect_err("no such card");
    assert_eq!((unknown.status(), unknown.error().code.as_str()), (404, "fleet.ready_to_try_unknown"));
    let elsewhere = answer(&rig, &rig.a_hosted_session().await, &newer, ReadyAnswer::LooksGood).await.expect_err("another Job's thread");
    assert_eq!(elsewhere.status(), 404, "a card is answered from the thread that holds it");
}

#[tokio::test]
async fn a_mark_on_the_build_note_answers_its_card() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    let mark = ipc::MarkBuildNoteLookedAt { branch: BRANCH.into(), tip: tip.clone(), verdict: Some(NoteVerdict::Good) };

    api::Commands::mark_build_note_looked_at(Arc::clone(&rig.fleet), mark).await.expect("marked");

    let one = card(&rig, &session, &tip).await;
    assert_eq!((one.state, one.verdict), (ReadyState::Answered, Some(NoteVerdict::Good)));
}

/// The Job's Needs you items for its cards.
async fn tries(rig: &Rig, session: &str) -> Vec<ipc::WaitingItem> {
    let items = rig.fleet.waiting_now(session).await.expect("the Job's list");
    items.into_iter().filter(|one| one.source == ipc::WaitingSource::ReadyToTry).collect()
}

/// Holds every compile until `open` is set, so an offer stays Checking while it is shut.
struct Gated(Arc<AtomicBool>);

impl Compiler for Gated {
    fn compile(&self, _tree: &Path, _what: Compile) -> Result<(), Broke> {
        while !self.0.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

/// He said on 4 Dec 2026 that a build not yet ready for him to do anything with should not be in Needs you.
#[tokio::test]
async fn an_offer_still_being_checked_raises_no_ready_to_try_until_its_check_says_ready() {
    let rig = a_rig();
    a_previewable_repository(&rig);
    let open = Arc::new(AtomicBool::new(false));
    rig.fleet.previewing().compiling_with(Arc::new(Gated(Arc::clone(&open))));
    let (session, tip) = a_job_offering(&rig, BRANCH, "crates/x/one.rs", "1").await;
    let offered = Arc::clone(&rig.fleet).offer_preview(None, offered(&session)).await.expect("offered");
    assert_eq!(offered.state, PreviewState::Checking);

    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Open, "the card stands in the thread as it is");
    assert!(tries(&rig, &session).await.is_empty(), "a build still being checked asks nothing of him");

    let mut watching = rig.fleet.events().subscribe();
    open.store(true, Ordering::SeqCst);
    checked(&rig).await;

    assert_eq!(tries(&rig, &session).await.len(), 1, "checked and ready, it waits on him");
    let item = format!("try:{session}");
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match watching.next().await {
                Some(api::Next::Send(delivered)) => {
                    if let ipc::Event::SessionChanged(record) = delivered.event {
                        if record.id.as_str() == session && record.waiting_for.iter().any(|one| one.id == item) {
                            return;
                        }
                    }
                }
                other => panic!("the stream ended or dropped: {other:?}"),
            }
        }
    })
    .await
    .expect("the Job's list goes out with the item once the check says ready");
}

#[tokio::test]
async fn an_open_card_waits_in_needs_you_until_answered_and_comes_back_with_its_reminder() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    let id = format!("try:{session}");

    let raised = tries(&rig, &session).await;
    let [item] = raised.as_slice() else { panic!("one item for the Job: {raised:?}") };
    assert_eq!((item.id.as_str(), item.text.as_str(), item.artifact.as_deref()), (id.as_str(), "Ready to try", Some(id.as_str())));
    let said = ipc::AnswerWaiting { session_id: SessionId::carried(session.as_str()), item_id: id.clone(), choice: None, text: Some("Fine".into()), mode: None, fixed: None, extras: Default::default() };
    let refused = Arc::clone(&rig.fleet).settle_waiting(said).await;
    assert_eq!(code(refused), "fleet.session_waiting_empty", "answered on its card, not here");

    answer(&rig, &session, &tip, ReadyAnswer::Remind { until: from_now(&rig, 3600) }).await.expect("put off");
    assert!(tries(&rig, &session).await.is_empty(), "a reminder holds it");
    rig.fleet.store().lock().await.keep_build_note_later(BRANCH, &tip, from_now(&rig, -1).as_str()).unwrap();
    rig.fleet.ready_cards_come_back().await;
    assert_eq!(tries(&rig, &session).await.len(), 1, "back when the reminder comes due");

    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");
    assert!(tries(&rig, &session).await.is_empty(), "an answer takes it off");
}

#[tokio::test]
async fn a_withdrawn_or_replaced_card_waits_on_nobody() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    let newer = branch_with(&rig, BRANCH, BRANCH, "crates/x/more.rs", "2");
    offer(&rig, offered(&session)).await.expect("offered again");

    let ids: Vec<String> = tries(&rig, &session).await.into_iter().map(|one| one.id).collect();
    assert_eq!(ids, [format!("try:{session}")], "the Job's one item stands for the newer card {newer}; the replaced card {tip} waits on nobody");

    Arc::clone(&rig.fleet).withdraw_preview(None, WithdrawPreview { session_id: Some(SessionId::carried(session.as_str())), branch: None }).await.expect("withdrawn");
    assert!(tries(&rig, &session).await.is_empty());
}

#[tokio::test]
async fn two_open_cards_of_one_job_raise_one_item_and_answering_both_leaves_none() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    rig.holds_branch(&session, "armada/two").await;
    let second = branch_with(&rig, "armada/two", &base(&rig), "crates/x/two.rs", "2");
    offer(&rig, OfferPreview { branch: Some("armada/two".into()), ..offered(&session) }).await.expect("offered the second");
    assert_eq!(cards(&rig, &session).await.iter().filter(|one| one.state == ReadyState::Open).count(), 2, "two open cards");

    let raised = tries(&rig, &session).await;
    let [item] = raised.as_slice() else { panic!("one item for two cards: {raised:?}") };
    let id = format!("try:{session}");
    assert_eq!((item.id.as_str(), item.text.as_str(), item.artifact.as_deref()), (id.as_str(), "Ready to try", Some(id.as_str())));

    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("first answered");
    assert_eq!(tries(&rig, &session).await.len(), 1, "one card still open");
    let asked = AnswerReadyToTry { session_id: SessionId::carried(session.as_str()), branch: "armada/two".into(), tip: second, answer: ReadyAnswer::LooksGood };
    api::Commands::answer_ready_to_try(Arc::clone(&rig.fleet), asked).await.expect("second answered");
    assert!(tries(&rig, &session).await.is_empty(), "both answered leaves none");
}

#[tokio::test]
async fn dismissing_the_ready_to_try_row_puts_away_only_the_cards_open_then() {
    let rig = a_rig();
    let (session, _tip) = an_offered_job(&rig).await;
    let id = format!("try:{session}");

    let dismissal = ipc::DismissWaiting { session_id: SessionId::carried(session.as_str()), item_id: id.clone(), reason: None, misread: false };
    Arc::clone(&rig.fleet).dismiss_waiting(dismissal).await.expect("dismissed");
    assert!(tries(&rig, &session).await.is_empty(), "the card open then is put away");

    rig.holds_branch(&session, "armada/two").await;
    branch_with(&rig, "armada/two", &base(&rig), "crates/x/two.rs", "2");
    offer(&rig, OfferPreview { branch: Some("armada/two".into()), ..offered(&session) }).await.expect("offered a new card");
    let raised = tries(&rig, &session).await;
    let [item] = raised.as_slice() else { panic!("the new card raises the row again: {raised:?}") };
    assert_eq!(item.id, id);
}

#[tokio::test]
async fn a_card_whose_offer_left_the_list_is_withdrawn_by_fleet() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    assert_eq!(tries(&rig, &session).await.len(), 1);

    // The branch moved, so Fleet drops the offer; no Job calls anything.
    branch_with(&rig, BRANCH, BRANCH, "crates/x/more.rs", "2");
    rig.fleet.previews_watched().await;
    checked(&rig).await;

    assert!(tries(&rig, &session).await.is_empty(), "the Job's row goes with the offer");
    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Withdrawn);
}

/// armada-ck4v: a card the sweep withdraws, of a branch the preview build does not hold (its offer went when it
/// merged), is told to the thread a client holds and leaves the record's Needs you. Read fresh it always was;
/// pushed it was not, so Bridge kept the card open and its row's × did nothing.
#[tokio::test]
async fn a_card_the_sweep_withdraws_outside_the_build_is_told_to_its_thread_and_leaves_needs_you() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    let id = SessionId::carried(session.as_str());
    Arc::clone(&rig.fleet).job_thread_served(JobThreadRead { session_id: id.clone(), before: None, limit: None, upto: None }).await.expect("the thread, held");
    let mut watching = rig.fleet.events().subscribe();

    // The offer leaves the list as a merge takes it: no news to the Job, and the build never held the branch.
    rig.fleet.store().lock().await.remove_preview_offered(&session, BRANCH).unwrap();
    rig.fleet.previews_watched().await;

    let (mut told, mut published) = (None, None);
    while let Ok(Some(Next::Send(delivered))) = tokio::time::timeout(Duration::from_secs(1), watching.next()).await {
        match delivered.event {
            ipc::Event::JobThreadTail(tail) if tail.session_id == id => {
                told = tail.items.into_iter().find_map(|item| match item {
                    ThreadItem::ReadyToTry(card) if card.tip == tip => Some(card.state),
                    _ => None,
                });
            }
            ipc::Event::SessionChanged(record) if record.id == id => published = Some(record.waiting_for),
            _ => {}
        }
    }
    assert_eq!(told, Some(ReadyState::Withdrawn), "the held thread is told the card is withdrawn");
    let waiting = published.expect("the Job's record is published");
    assert!(!waiting.iter().any(|one| one.source == ipc::WaitingSource::ReadyToTry), "no Ready to try row: {waiting:?}");
}

#[tokio::test]
async fn withdrawing_a_branch_with_open_cards_and_no_offer_takes_the_cards_back() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    rig.fleet.store().lock().await.remove_preview_offered(&session, BRANCH).unwrap();
    assert_eq!(tries(&rig, &session).await.len(), 1, "the card outlived its offer");

    let withdraw = || WithdrawPreview { session_id: Some(SessionId::carried(session.as_str())), branch: Some(BRANCH.into()) };
    Arc::clone(&rig.fleet).withdraw_preview(None, withdraw()).await.expect("withdrawn with no offer standing");
    assert!(tries(&rig, &session).await.is_empty());
    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Withdrawn);

    let again = Arc::clone(&rig.fleet).withdraw_preview(None, withdraw()).await;
    assert_eq!(code(again), "fleet.preview_not_offered", "neither an offer nor an open card");
}

#[tokio::test]
async fn an_answered_card_stays_answered_when_its_branch_is_withdrawn() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;
    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");

    Arc::clone(&rig.fleet).withdraw_preview(None, WithdrawPreview { session_id: Some(SessionId::carried(session.as_str())), branch: None }).await.expect("the offer withdrawn");

    assert_eq!(card(&rig, &session, &tip).await.state, ReadyState::Answered);
}

/// What the rail reads of a Job's offers, for a workflow with a previewing step.
async fn offered_as_the_rail_reads_it(rig: &Rig, session: &str) -> bool {
    let steps = vec![fleet::rail::RailStep { previews: true, ..fleet_support::session_rail::step("Try") }];
    let store = rig.fleet.store().lock().await;
    let kept = store.session(session).ok().flatten().expect("the Job");
    fleet::rail_keeping::rail_read(&store, &kept, true, steps).expect("read").extra.offered
}

/// **An offer is a fact the rail keeps**: it is read once the Job offers, and a withdrawal does not take it back, so
/// a previewing step stays held until his Looks good and not until the offer is gone.
#[tokio::test]
async fn the_rail_reads_an_offer_once_made_and_a_withdrawal_does_not_take_it_back() {
    let rig = a_rig();
    a_previewable_repository(&rig);
    let (session, _tip) = a_job_offering(&rig, BRANCH, "crates/x/one.rs", "1").await;
    assert!(!offered_as_the_rail_reads_it(&rig, &session).await, "nothing offered yet");

    offer(&rig, offered(&session)).await.expect("offered");
    assert!(offered_as_the_rail_reads_it(&rig, &session).await, "offered");

    Arc::clone(&rig.fleet).withdraw_preview(None, WithdrawPreview { session_id: Some(SessionId::carried(session.as_str())), branch: None }).await.expect("withdrawn");
    assert!(offered_as_the_rail_reads_it(&rig, &session).await, "withdrawn: the note is kept, so the step stays held");
}

// ---- Try it, on a card that runs in the Job's own slot -----------------------------------------------------

/// A step that does the one thing `change` sets.
fn doing(say: &str, change: impl FnOnce(&mut PreviewStep)) -> PreviewStep {
    let mut one = step(say, None);
    change(&mut one);
    one
}

fn running(line: String) -> PreviewStep {
    doing("Run it", |one| one.run = Some(line))
}

/// A Job in a repository with no `scripts/preview` that has offered its branch with `steps`, and its tip.
async fn a_try_in_the_slot(rig: &Rig, steps: Vec<PreviewStep>) -> (String, String) {
    let (session, tip) = a_job_offering(rig, BRANCH, "crates/x/one.rs", "1").await;
    offer(rig, OfferPreview { steps: Some(steps), ..offered(&session) }).await.expect("offered");
    (session, tip)
}

async fn try_it(rig: &Rig, session: &str, tip: &str) -> Result<ipc::ReadyTryStarted, Refusal> {
    let asked = TryReadyToTry { session_id: SessionId::carried(session), branch: BRANCH.into(), tip: tip.into() };
    api::Commands::try_ready_to_try(Arc::clone(&rig.fleet), asked).await
}

/// Where each step of the card stands once a press has run as far as it will: every step that does something is done, or one failed.
async fn tried(rig: &Rig, session: &str, tip: &str) -> Vec<TryStepState> {
    for _ in 0..6000 {
        let one = card(rig, session, tip).await;
        let does = |at: usize| one.steps[at].run.is_some() || one.steps[at].open.is_some() || one.steps[at].server.is_some() || one.steps[at].request.is_some();
        let states = one.step_states.clone();
        let over = states.iter().all(|state| state.state != TryStep::Running)
            && (states.iter().any(|state| state.state == TryStep::Failed) || (0..states.len()).filter(|at| does(*at)).all(|at| states[at].state == TryStep::Done));
        if over {
            return states;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    panic!("the steps never settled");
}

async fn terminals(rig: &Rig, session: &str) -> Vec<ipc::ListedTerminal> {
    rig.fleet.list_terminals(None, ListTerminals { session_id: Some(SessionId::carried(session)) }).await.expect("listed").terminals
}

/// Once a press has opened the Job's terminal, its shell stopped and gone: a runtime that shuts down waits on a shell still open.
async fn ends_its_terminal(rig: &Rig, session: &str) {
    eventually(|| async { !terminals(rig, session).await.is_empty() }).await;
    for one in terminals(rig, session).await {
        let _ = rig.fleet.stop_session_run(StopSessionRun { run_id: one.run_id.clone() }).await;
        eventually(|| async { !rig.fleet.observe_session_run(one.run_id.clone()).await.is_ok_and(|seen| seen.live.is_ok()) }).await;
    }
}

fn standing(states: &[TryStepState]) -> Vec<TryStep> {
    states.iter().map(|one| one.state).collect()
}

#[tokio::test]
async fn a_try_in_the_slot_is_an_open_card_ready_at_once_with_every_step_waiting() {
    let rig = a_rig();
    let steps = vec![running("pnpm seed:declined".into()), step("Look at the page", None), doing("Read the notes", |one| one.open = Some("docs/notes.md".into()))];
    fs::create_dir_all(rig.home.path().join("docs")).unwrap();
    fs::write(rig.home.path().join("docs/notes.md"), "notes").unwrap();
    let (session, tip) = a_try_in_the_slot(&rig, steps).await;

    let one = card(&rig, &session, &tip).await;

    assert_eq!((one.state, one.in_slot, one.in_build), (ReadyState::Open, true, false), "ready at once, with no preview build to hold it");
    assert_eq!(standing(&one.step_states), [TryStep::Waiting; 3], "one a step, waiting until a press");
    assert_eq!((one.steps[0].run.as_deref(), one.steps[2].open.as_deref()), (Some("pnpm seed:declined"), Some("docs/notes.md")));
    assert!(rig.fleet.preview_offers_read().await.refresh.is_none(), "it is never on a Refresh row");
}

#[tokio::test]
async fn a_card_in_the_preview_runs_no_steps_and_is_not_in_the_slot() {
    let rig = a_rig();
    let (session, tip) = an_offered_job(&rig).await;

    let one = card(&rig, &session, &tip).await;
    assert_eq!((one.in_slot, one.step_states.len()), (false, 0));
    assert_eq!(code(try_it(&rig, &session, &tip).await), "fleet.ready_to_try_not_in_slot");
}

#[tokio::test]
async fn try_it_refuses_a_card_nobody_offered_one_he_answered_and_one_whose_steps_are_running() {
    let rig = a_rig();
    let marker = rig.home.path().join("never");
    let (session, tip) = a_try_in_the_slot(&rig, vec![running(format!("sleep 30; touch {}", marker.display()))]).await;

    assert_eq!(code(try_it(&rig, &session, "0000000").await), "fleet.ready_to_try_unknown");
    try_it(&rig, &session, &tip).await.expect("begun");
    assert_eq!(code(try_it(&rig, &session, &tip).await), "fleet.ready_to_try_running", "a second press while the first runs");
    // Once its step is running the press opens its terminal whatever is answered next, so there is one to end.
    eventually(|| async { card(&rig, &session, &tip).await.step_states[0].state == TryStep::Running }).await;
    answer(&rig, &session, &tip, ReadyAnswer::LooksGood).await.expect("answered");
    assert_eq!(code(try_it(&rig, &session, &tip).await), "fleet.ready_to_try_settled", "an answered card");
    ends_its_terminal(&rig, &session).await;
}

#[tokio::test]
async fn one_press_runs_the_steps_in_order_stops_at_the_one_that_fails_and_the_next_starts_from_it() {
    let rig = a_rig();
    let (log, gate) = (rig.home.path().join("try.log"), rig.home.path().join("gate"));
    let steps = vec![
        running(format!("echo one >> {}", log.display())),
        step("Check the gate", None),
        running(format!("test -f {}", gate.display())),
        running(format!("echo three >> {}", log.display())),
    ];
    let (session, tip) = a_try_in_the_slot(&rig, steps).await;

    assert_eq!(try_it(&rig, &session, &tip).await.expect("begun"), ipc::ReadyTryStarted { started: true });
    let first = tried(&rig, &session, &tip).await;

    assert_eq!(standing(&first), [TryStep::Done, TryStep::Waiting, TryStep::Failed, TryStep::Waiting], "it stopped at the failure, a step with only a say was left");
    let why = first[2].why.clone().expect("a why");
    assert!(why.contains("exited 1"), "{why}");
    assert_eq!(fs::read_to_string(&log).unwrap(), "one\n", "the step after it never ran");

    fs::write(&gate, "").unwrap();
    try_it(&rig, &session, &tip).await.expect("begun again");
    let second = tried(&rig, &session, &tip).await;

    assert_eq!(standing(&second), [TryStep::Done, TryStep::Waiting, TryStep::Done, TryStep::Done]);
    assert_eq!(fs::read_to_string(&log).unwrap(), "one\nthree\n", "the step that was done is not run again");
    ends_its_terminal(&rig, &session).await;
}

#[tokio::test]
async fn an_open_step_is_done_once_it_is_opened_and_a_step_with_only_a_say_is_skipped() {
    let rig = a_rig();
    fs::create_dir_all(rig.home.path().join("docs")).unwrap();
    fs::write(rig.home.path().join("docs/notes.md"), "notes").unwrap();
    let steps = vec![step("Read what changed", None), doing("Open the notes", |one| one.open = Some("docs/notes.md".into()))];
    let (session, tip) = a_try_in_the_slot(&rig, steps).await;

    try_it(&rig, &session, &tip).await.expect("begun");
    let states = tried(&rig, &session, &tip).await;

    assert_eq!(standing(&states), [TryStep::Waiting, TryStep::Done]);
    let held = rig.fleet.store().lock().await.attachments_of(&store::Holder::session(&session)).unwrap();
    assert!(held.iter().any(|one| one.kind == "artifact" && one.target.ends_with("docs/notes.md")), "it is a tab of the Job");
}
