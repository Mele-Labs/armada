//! The claim, written before the code: **a Job sends a quiz one round at a time with `quiz` and ends its turn. A
//! round that breaks a rule is refused with each broken part named; a good one answers its id and number. An open
//! round is one Needs you item, `quiz:<round>`, carrying the round, and it goes when he answers it. His answer is one
//! message to the Job. Fleet writes the quiz's page as a block document, a table row a question kept under its id, which
//! Wrap up ends with what is not settled, and his Discuss on a question is a margin thread on its row the Job answers in.**
//! `crates/ipc/operations/quiz.toml`, `answer_quiz_round.toml` and `discuss_quiz_question.toml`.

use std::path::PathBuf;
use std::sync::Arc;

use api::{HostedSessions, Margins, Refusal, Sessions};
use ipc::blocks::{BlockBody, BlockDocument, CellKind};
use ipc::{
    AnswerQuizRound, AnswerThread, CommentMargin, DiscussQuizQuestion, GetMarginThreads, MarginAnchor, MarginOn, MarginState, QuizAnswer, QuizEnd, QuizOption,
    PlanGate, PlanGroupInput, QuizQuestion, QuizRoundSent, QuizSaid, QuizSpeaker, SendQuizRound, SessionId, WaitingSource, WithdrawQuiz,
};

use fleet_support::document_answers::{record_of, revision_kept, sent, the_document, waits};
use fleet_support::session_host::{rig_placing, Rig};
use fleet_support::session_plan::{group, plan, recorded};

const SLOT: u32 = 3;
const ASK: &str = "Ask before landing?";
const START: &str = "Start Jobs on its own?";
const MODEL: &str = "Which model does the first mate run on?";

/// A Job holding slot `SLOT`, whose tree is made, and which has had a turn so a message reaches it.
async fn in_a_worktree(rig: &Rig) -> (SessionId, PathBuf) {
    let id = rig.start().await;
    let mut hosting = rig.fleet.store().lock().await.hosting(id.as_str()).expect("read").expect("hosted");
    hosting.lease_slot = Some(SLOT);
    hosting.lease_branch = Some("armada/a-quiz".to_string());
    rig.fleet.store().lock().await.keep_hosting(&hosting).expect("kept");
    let tree = PathBuf::from(adapter_traits::slot_path(&rig.root, SLOT));
    std::fs::create_dir_all(&tree).expect("a tree");
    rig.send(&id, "run a quiz").await;
    rig.stand_in.init(0);
    (id, tree)
}

fn question(id: Option<&str>, words: &str, options: &[(&str, &str)]) -> QuizQuestion {
    QuizQuestion {
        id: id.map(str::to_string),
        question: words.to_string(),
        header: String::new(),
        multi: false,
        options: options.iter().map(|(label, cost)| QuizOption { label: (*label).into(), cost: (*cost).into() }).collect(),
    }
}

fn asks() -> QuizQuestion {
    question(Some("q1"), ASK, &[("Ask", "One more press a landing"), ("Never ask", "A bad merge lands unseen")])
}

fn round_of(id: &SessionId, title: &str, questions: Vec<QuizQuestion>) -> SendQuizRound {
    SendQuizRound { session_id: Some(id.clone()), quiz: title.to_string(), questions, left: Vec::new(), wrap_pick: false, summary: None }
}

async fn send_round(rig: &Rig, send: SendQuizRound) -> Result<QuizRoundSent, Refusal> {
    Arc::clone(&rig.fleet).quiz_round_sent(None, send).await
}

fn refused(result: Result<QuizRoundSent, Refusal>) -> String {
    match result {
        Err(Refusal::Unacceptable(why)) => {
            assert_eq!(why.code, "fleet.quiz_refused");
            why.message
        }
        other => panic!("refused as unacceptable: {other:?}"),
    }
}

fn answer_of(question: &str, chosen: &[&str]) -> QuizAnswer {
    QuizAnswer { question: question.into(), chosen: chosen.iter().map(|one| (*one).into()).collect(), other: None, note: None, skipped: false, more_like_this: false }
}

fn answering(id: &SessionId, round: &str, answers: Vec<QuizAnswer>, end: QuizEnd) -> AnswerQuizRound {
    AnswerQuizRound { session_id: id.clone(), round: round.into(), answers, end }
}

async fn answered(rig: &Rig, send: AnswerQuizRound) {
    Arc::clone(&rig.fleet).answer_quiz_round(send).await.expect("answered");
}

async fn waiting_quiz(rig: &Rig, id: &SessionId) -> Vec<ipc::WaitingItem> {
    record_of(rig, id).await.waiting_for.into_iter().filter(|one| one.source == WaitingSource::Quiz).collect()
}

/// The quiz's page as Fleet keeps it, read by the rules a block document is read by.
fn page_in(rig: &Rig, id: &SessionId, name: &str) -> BlockDocument {
    let bytes = std::fs::read(rig.fleet.page_home(id.as_str(), name)).expect("the quiz's page");
    ipc::blocks::read_kept(&bytes).unwrap_or_else(|said| panic!("{said}"))
}

/// Each block's id and type.
fn shape_of(page: &BlockDocument) -> Vec<(String, &'static str)> {
    page.blocks
        .iter()
        .map(|block| {
            let kind = match &block.body {
                BlockBody::Prose { .. } => "prose",
                BlockBody::Heading { .. } => "heading",
                BlockBody::Table { .. } => "table",
                BlockBody::List { .. } => "list",
                _ => "other",
            };
            (block.id.clone().unwrap_or_default(), kind)
        })
        .collect()
}

/// The words of the block `id`: a prose's or heading's text, a list's items, or a table's rows a cell at a time.
fn words_of(page: &BlockDocument, id: &str) -> Vec<String> {
    match &page.blocks.iter().find(|block| block.id.as_deref() == Some(id)).expect("the block").body {
        BlockBody::Prose { text, .. } | BlockBody::Heading { text, .. } => vec![text.clone()],
        BlockBody::List { items, .. } => items.clone(),
        BlockBody::Table { rows, .. } => rows.iter().map(|row| row.iter().map(|cell| cell.text()).collect::<Vec<_>>().join(" | ")).collect(),
        other => panic!("words of {other:?}"),
    }
}

/// The Decisions table's row ids.
fn row_ids_of(page: &BlockDocument) -> Vec<String> {
    page.blocks
        .iter()
        .find_map(|block| match &block.body {
            BlockBody::Table { row_ids, .. } => Some(row_ids.clone()),
            _ => None,
        })
        .expect("the Decisions table")
}

#[tokio::test]
async fn a_round_that_breaks_a_rule_is_refused_with_each_broken_part_named() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
    let two = || vec![("Ask", "A press"), ("Never", "A risk")];
    let with = |questions: Vec<QuizQuestion>| round_of(&id, "First mate", questions);

    assert!(refused(send_round(&rig, with(Vec::new())).await).contains("a round holds one to 4 questions, and this one holds 0"));
    let five: Vec<QuizQuestion> = (1..=5).map(|at| question(Some(&format!("q{at}")), &format!("Question {at}?"), &two())).collect();
    assert!(refused(send_round(&rig, with(five)).await).contains("a round holds one to 4 questions, and this one holds 5"));
    assert!(refused(send_round(&rig, with(vec![question(None, ASK, &[("Ask", "A press")])])).await).contains("question 1 has 1 options"));
    let many = [("a", "1"), ("b", "2"), ("c", "3"), ("d", "4"), ("e", "5")];
    assert!(refused(send_round(&rig, with(vec![question(None, ASK, &many)])).await).contains("question 1 has 5 options"));
    assert!(refused(send_round(&rig, with(vec![question(None, ASK, &[("Ask", "A press"), ("Never", " ")])])).await).contains("question 1, option 2 has no cost"));
    assert!(refused(send_round(&rig, with(vec![question(None, "Ask before landing", &two())])).await).contains("question 1 (\"Ask before landing\") must end with ?"));
    assert!(refused(send_round(&rig, round_of(&id, "  ", vec![asks()])).await).contains("the quiz has no title"));

    // Every broken part is named at once, and nothing is kept or written.
    let both = refused(send_round(&rig, round_of(&id, "", vec![question(None, "No mark", &[("Ask", "")])])).await);
    for part in ["the quiz has no title", "question 1 (\"No mark\") must end with ?", "question 1 has 1 options", "question 1, option 1 has no cost"] {
        assert!(both.contains(part), "{part}: {both}");
    }
    assert!(waiting_quiz(&rig, &id).await.is_empty());
    assert!(!tree.join(".armada/documents").exists(), "a refusal writes no page");
}

/// `features.quizzes`, saved as a person saves it in Settings.
async fn quizzes_switched(rig: &Rig, on: bool) {
    let save = ipc::SaveSettings { changes: std::collections::BTreeMap::from([("features.quizzes".to_string(), Some(ipc::SettingValue::Bool(on)))]) };
    api::Settings::save_settings(rig.fleet.as_ref(), save).await.expect("saved");
}

#[tokio::test]
async fn switched_off_a_round_is_refused_in_a_sentence_and_a_kept_one_waits_until_it_is_on() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
    send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.expect("kept while on");
    assert_eq!(waiting_quiz(&rig, &id).await.len(), 1);

    quizzes_switched(&rig, false).await;
    match send_round(&rig, round_of(&id, "Landing", vec![asks()])).await {
        Err(Refusal::Unacceptable(why)) => {
            assert_eq!(why.code, "fleet.quizzes_off");
            assert!(why.message.contains("quizzes are switched off in Settings"), "{}", why.message);
        }
        other => panic!("refused as unacceptable: {other:?}"),
    }
    assert!(waiting_quiz(&rig, &id).await.is_empty(), "no round is raised while quizzes are off");
    assert!(!std::path::Path::new(&rig.fleet.page_home(id.as_str(), "quiz-landing.json")).exists(), "a refusal writes no page");
    assert!(!tree.join(".armada/documents").exists(), "nor anything in the Job's checkout");

    quizzes_switched(&rig, true).await;
    assert_eq!(waiting_quiz(&rig, &id).await.len(), 1, "the round kept before is raised again");
}

#[tokio::test]
async fn a_good_round_answers_its_id_and_number_and_the_number_counts_up_for_each_title() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let first = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.expect("kept");
    let second = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.expect("kept");
    let other = send_round(&rig, round_of(&id, "Landing", vec![asks()])).await.expect("kept");
    assert_eq!((first.number, second.number, other.number), (1, 2, 1));
    assert_ne!(first.round, second.round);
    assert_eq!(first.next, "End your turn; Fleet tells you when he sends the round.");
    assert!(!first.round.is_empty());
}

#[tokio::test]
async fn an_open_round_is_one_needs_you_item_that_goes_when_it_is_answered() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
    let mut send = round_of(&id, "First mate", vec![asks(), question(None, START, &[("No", "Slower"), ("Yes", "Surprises")])]);
    send.left = vec!["Which Jobs it may start".into()];
    send.wrap_pick = true;
    let sent_round = send_round(&rig, send).await.expect("kept");

    let items = waiting_quiz(&rig, &id).await;
    assert_eq!(items.len(), 1);
    let item = &items[0];
    assert_eq!((item.id.as_str(), item.text.as_str()), (format!("quiz:{}", sent_round.round).as_str(), "Quiz: First mate, round 1"));
    let view = item.quiz.as_ref().expect("the round");
    assert_eq!((view.round.as_str(), view.quiz.as_str(), view.number, view.wrap_pick), (sent_round.round.as_str(), "First mate", 1, true));
    assert_eq!(view.left, ["Which Jobs it may start"]);
    assert_eq!(view.questions.len(), 2);
    assert_eq!((view.questions[0].id.as_str(), view.questions[0].question.as_str()), ("q1", ASK));
    assert_eq!(view.questions[0].options[0].label, "Ask");
    assert_eq!(view.questions[0].options[0].cost, "One more press a landing");
    assert_eq!(view.questions[1].id, "q2", "Fleet names a question the Job left unnamed");
    assert!(view.questions.iter().all(|one| one.talk.is_empty()));
    assert_eq!(view.page, rig.fleet.page_home(id.as_str(), "quiz-first-mate.json"), "the page is a block document Fleet keeps");
    assert!(std::path::Path::new(&view.page).is_file());
    assert!(!tree.join(".armada/documents/quiz-first-mate.html").exists(), "no HTML page, and nothing in the Job's checkout");

    // Fleet's For you tab reads the same list.
    let for_you = Arc::clone(&rig.fleet).get_for_you(Some(id.clone())).await.expect("for you");
    assert!(for_you.waiting.iter().any(|row| row.id == item.id), "{:?}", for_you.waiting);

    answered(&rig, answering(&id, &sent_round.round, vec![answer_of("q1", &["Ask"])], QuizEnd::KeepGoing)).await;
    assert!(waiting_quiz(&rig, &id).await.is_empty(), "{:?}", waits(&record_of(&rig, &id).await));
}

#[tokio::test]
async fn answering_tells_the_job_in_one_message_and_answering_twice_is_refused() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let questions = vec![asks(), question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")]), question(Some("q3"), MODEL, &[("Opus", "Dear"), ("Sonnet", "Weaker")])];
    let one = send_round(&rig, round_of(&id, "First mate", questions.clone())).await.unwrap();
    let two = send_round(&rig, round_of(&id, "First mate", questions.clone())).await.unwrap();
    let three = send_round(&rig, round_of(&id, "First mate", questions)).await.unwrap();

    let mut ask = answer_of("q1", &["Ask"]);
    ask.note = Some("only on Fridays".into());
    ask.more_like_this = true;
    let mut start = answer_of("q2", &[]);
    start.skipped = true;
    let mut model = answer_of("q3", &[]);
    model.other = Some("the small one".into());
    let marks = vec![ask, start, model];
    let before = sent(&rig.rows(&id).await).len();

    answered(&rig, answering(&id, &one.round, marks.clone(), QuizEnd::KeepGoing)).await;
    answered(&rig, answering(&id, &two.round, marks.clone(), QuizEnd::WrapUp)).await;
    answered(&rig, answering(&id, &three.round, marks.clone(), QuizEnd::Other { text: "Let me think about it".into() })).await;

    let said = sent(&rig.rows(&id).await);
    assert_eq!(said.len(), before + 3, "one message a round: {said:?}");
    let lines = format!(
        "- {ASK} -> Ask; note: only on Fridays; more like this\n- {START} -> skipped\n- {MODEL} -> Other: the small one"
    );
    assert_eq!(said[before], format!("Quiz \"First mate\", round 1, answered.\n{lines}\nHe chose: Keep going."));
    assert_eq!(
        said[before + 1],
        format!("Quiz \"First mate\", round 2, answered.\n{lines}\nHe chose: Wrap up. The quiz is over; write the summary with the quiz act's summary field or end it.")
    );
    assert_eq!(said[before + 2], format!("Quiz \"First mate\", round 3, answered.\n{lines}\nHe said: Let me think about it"));

    // A round answered is answered: a second answer is a 409 and tells the Job nothing more.
    let Err(Refusal::IllegalMove(why)) = Arc::clone(&rig.fleet).answer_quiz_round(answering(&id, &one.round, marks.clone(), QuizEnd::KeepGoing)).await else {
        panic!("answering twice is a 409")
    };
    assert_eq!(why.code, "fleet.quiz_settled");
    assert_eq!(sent(&rig.rows(&id).await).len(), before + 3);
    // A round the Job has none of is a 404, and an answer to no question of it is refused.
    let Err(Refusal::NotFound(why)) = Arc::clone(&rig.fleet).answer_quiz_round(answering(&id, "nothing", Vec::new(), QuizEnd::KeepGoing)).await else {
        panic!("an unknown round is a 404")
    };
    assert_eq!(why.code, "fleet.quiz_unknown");
}

#[tokio::test]
async fn the_page_is_a_block_document_a_row_a_question_under_its_id_and_wrap_up_lists_what_is_not_settled() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let mut send = round_of(&id, "First mate", vec![asks(), question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")])]);
    send.summary = Some("It asks before it lands.\n\nIt does not start Jobs yet.".into());
    send.left = vec!["Which Jobs it may start".into(), "What it says <b>aloud</b>".into()];
    let sent_round = send_round(&rig, send).await.unwrap();
    let home = rig.fleet.page_home(id.as_str(), "quiz-first-mate.json");
    revision_kept(&rig, &id, &home, "1").await;

    // Open, the page already holds each question as a row under its id, with no answer yet.
    let open = page_in(&rig, &id, "quiz-first-mate.json");
    assert_eq!((open.title.as_str(), open.kind.as_str()), ("First mate quiz", "quiz"));
    let shape: Vec<(String, &str)> = ["summary-1", "summary-2", "decisions", "decisions-table"].into_iter().map(String::from).zip(["prose", "prose", "heading", "table"]).collect();
    assert_eq!(shape_of(&open), shape);
    assert_eq!(words_of(&open, "summary-1"), ["It asks before it lands."]);
    assert_eq!(words_of(&open, "summary-2"), ["It does not start Jobs yet."]);
    assert_eq!(words_of(&open, "decisions"), ["Decisions"]);
    let BlockBody::Table { columns, .. } = &open.blocks[3].body else { panic!("a table") };
    assert_eq!(columns.iter().map(|one| (one.label(), one.kind())).collect::<Vec<_>>(), [("Question", CellKind::Text), ("Your answer", CellKind::Text), ("Round", CellKind::Number)]);
    assert_eq!(words_of(&open, "decisions-table"), [format!("{ASK} |  | 1"), format!("{START} |  | 1")]);
    assert_eq!(row_ids_of(&open), ["q-q1", "q-q2"]);

    let mut ask = answer_of("q1", &["Ask"]);
    ask.note = Some("on <Fridays>".into());
    let mut start = answer_of("q2", &[]);
    start.skipped = true;
    answered(&rig, answering(&id, &sent_round.round, vec![ask, start], QuizEnd::KeepGoing)).await;
    let kept = page_in(&rig, &id, "quiz-first-mate.json");
    assert_eq!(words_of(&kept, "decisions-table"), [format!("{ASK} | Ask; Note: on <Fridays> | 1"), format!("{START} | Skipped | 1")]);
    // He kept going, so nothing is listed as not settled.
    assert_eq!(shape_of(&kept).len(), 4, "{:?}", shape_of(&kept));

    // Wrap up: the next round, answered with Wrap up, ends the quiz, and what is left is listed as not settled.
    let mut next = round_of(&id, "First mate", vec![question(Some("q1"), ASK, &[("Ask", "A press"), ("Never", "A risk")])]);
    next.left = vec!["Which Jobs it may start".into(), "What it says <b>aloud</b>".into()];
    let last = send_round(&rig, next).await.unwrap();
    answered(&rig, answering(&id, &last.round, vec![answer_of("q1", &["Never"])], QuizEnd::WrapUp)).await;
    let wrapped = page_in(&rig, &id, "quiz-first-mate.json");
    assert_eq!(shape_of(&wrapped)[4..], [(String::from("not-settled"), "heading"), (String::from("not-settled-list"), "list")]);
    assert_eq!(words_of(&wrapped, "not-settled"), ["Not settled"]);
    assert_eq!(words_of(&wrapped, "not-settled-list"), ["Which Jobs it may start", "What it says <b>aloud</b>"]);
    // The newest answer wins a question, under the round it was given in; each row keeps its id, and the summary stays.
    assert_eq!(words_of(&wrapped, "decisions-table"), [format!("{ASK} | Never | 2"), format!("{START} | Skipped | 1")]);
    assert_eq!(row_ids_of(&wrapped), ["q-q1", "q-q2"]);
    assert_eq!(words_of(&wrapped, "summary-1"), ["It asks before it lands."]);
    // The next round asked q1 in the same words and changed nothing on the page, so it kept no revision of its own.
    revision_kept(&rig, &id, &home, "3").await;
    assert!(!record_of(&rig, &id).await.waiting_for.iter().any(|one| one.source == WaitingSource::Document && one.id == format!("document:{home}")), "his answers are the decision; no Approve item");
}

#[tokio::test]
async fn a_quiz_page_never_asks_for_approval_so_answering_it_closes_no_gate_waiting_on_a_document() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let direction = PlanGroupInput { gate: PlanGate::DocumentApproved, ..group(None, "Direction settled", "docs-writer", &["docs"], &[(None, "Write the direction page")]) };
    recorded(&rig, plan(&id, vec![direction])).await;

    let sent_round = send_round(&rig, round_of(&id, "How Jobs work", vec![asks()])).await.unwrap();
    let home = rig.fleet.page_home(id.as_str(), "quiz-how-jobs-work.json");
    revision_kept(&rig, &id, &home, "1").await;
    answered(&rig, answering(&id, &sent_round.round, vec![answer_of("q1", &["Ask"])], QuizEnd::KeepGoing)).await;
    revision_kept(&rig, &id, &home, "2").await;

    let record = record_of(&rig, &id).await;
    assert!(!record.waiting_for.iter().any(|one| one.source == WaitingSource::Document), "the gate waits on the direction page, not the quiz: {:?}", waits(&record));
    let page = the_document(&record, &home).expect("the quiz page is kept");
    assert_ne!(page.detail.get(ipc::DOCUMENT_ASKED).map(String::as_str), Some("true"), "{:?}", page.detail);
    assert!(rig.fleet.gates_kept(id.as_str()).await.is_empty(), "no gate closed");
}

#[tokio::test]
async fn a_round_with_no_summary_draws_none() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let mut blank = round_of(&id, "Quiet", vec![asks()]);
    blank.summary = Some("  \n\n ".into());
    send_round(&rig, blank).await.unwrap();
    let page = page_in(&rig, &id, "quiz-quiet.json");
    assert_eq!(shape_of(&page)[0], (String::from("decisions"), "heading"), "no paragraph and no placeholder");

    // Blank lines between paragraphs draw no empty paragraph either.
    let mut spaced = round_of(&id, "Spaced", vec![asks()]);
    spaced.summary = Some("One.\n\n\n\n  \n\nTwo.".into());
    send_round(&rig, spaced).await.unwrap();
    let page = page_in(&rig, &id, "quiz-spaced.json");
    assert_eq!(shape_of(&page)[..3].iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["summary-1", "summary-2", "decisions"]);
    assert_eq!((words_of(&page, "summary-1"), words_of(&page, "summary-2")), (vec![String::from("One.")], vec![String::from("Two.")]));
}

#[tokio::test]
async fn his_words_on_a_question_open_a_margin_thread_on_its_row_the_job_answers_in_and_the_card_reads_it_as_talk() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let sent_round = send_round(&rig, round_of(&id, "First mate", vec![asks(), question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")])])).await.unwrap();
    let home = rig.fleet.page_home(id.as_str(), "quiz-first-mate.json");
    revision_kept(&rig, &id, &home, "1").await;
    let discuss = |text: &str| DiscussQuizQuestion { session_id: id.clone(), round: sent_round.round.clone(), question: "q1".into(), text: text.into() };
    let before = sent(&rig.rows(&id).await).len();

    // Words say something, and a question the round does not hold is not one.
    let Err(Refusal::Unacceptable(why)) = Arc::clone(&rig.fleet).discuss_quiz_question(discuss("  ")).await else { panic!("blank words are a 422") };
    assert_eq!(why.code, "fleet.quiz_discuss_blank");
    let mut elsewhere = discuss("Why?");
    elsewhere.question = "q9".into();
    let Err(Refusal::NotFound(why)) = Arc::clone(&rig.fleet).discuss_quiz_question(elsewhere).await else { panic!("an unknown question is a 404") };
    assert_eq!(why.code, "fleet.quiz_unknown");

    Arc::clone(&rig.fleet).discuss_quiz_question(discuss("Why ask at all?")).await.unwrap();
    let threads = rig.fleet.get_margin_threads(GetMarginThreads { session_id: id.clone(), document: "quiz-first-mate.json".into() }).await.unwrap();
    assert_eq!(threads.threads.len(), 1);
    let thread = &threads.threads[0];
    assert_eq!((thread.anchor.quote.as_str(), thread.anchor.block.as_deref(), thread.state, thread.gone), (ASK, Some("q-q1"), MarginState::Open, false));
    assert_eq!(thread.anchor.section.as_deref(), Some("Decisions"));
    assert_eq!(sent(&rig.rows(&id).await).len(), before + 1, "the Job is told once");

    let answer = AnswerThread { session_id: Some(id.clone()), thread: thread.id.clone(), text: "Because a bad merge costs more.".into() };
    Arc::clone(&rig.fleet).answer_thread(None, answer).await.unwrap();
    // A second word joins the open thread rather than opening another.
    Arc::clone(&rig.fleet).discuss_quiz_question(discuss("And on Fridays?")).await.unwrap();
    let threads = rig.fleet.get_margin_threads(GetMarginThreads { session_id: id.clone(), document: "quiz-first-mate.json".into() }).await.unwrap();
    assert_eq!(threads.threads.len(), 1);

    let item = waiting_quiz(&rig, &id).await.pop().expect("the round still waits");
    let view = item.quiz.expect("the round");
    let talk: Vec<(QuizSpeaker, &str)> = view.questions[0].talk.iter().map(|one: &QuizSaid| (one.by, one.text.as_str())).collect();
    assert_eq!(
        talk,
        [(QuizSpeaker::You, "Why ask at all?"), (QuizSpeaker::Agent, "Because a bad merge costs more."), (QuizSpeaker::You, "And on Fridays?")]
    );
    assert!(view.questions[1].talk.is_empty(), "the other question has no talk");
}

/// The block reader's two buttons on a row: Discuss opens a margin thread on the row's question through the reader's
/// notes, which the card's Discuss then joins, and More like this rides with his round as the question the row names.
#[tokio::test]
async fn discuss_on_a_row_of_the_page_and_more_like_this_reach_the_thread_and_the_round_as_the_card_does() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let sent_round = send_round(&rig, round_of(&id, "First mate", vec![asks(), question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")])])).await.unwrap();
    let home = rig.fleet.page_home(id.as_str(), "quiz-first-mate.json");
    revision_kept(&rig, &id, &home, "1").await;
    let page = page_in(&rig, &id, "quiz-first-mate.json");
    let rows = row_ids_of(&page);

    // Discuss on the first row: a note on the question's words, anchored on its row, as the reader sends it.
    let anchor = MarginAnchor { quote: ASK.into(), block: Some(rows[0].clone()), section: Some("Decisions".into()), plan: None };
    let comment = CommentMargin { session_id: id.clone(), document: home.clone(), on: MarginOn::Passage { anchor }, text: "Why ask at all?".into(), hold: false };
    Arc::clone(&rig.fleet).comment_margin(comment).await.expect("a thread on the row");
    let discuss = DiscussQuizQuestion { session_id: id.clone(), round: sent_round.round.clone(), question: "q1".into(), text: "And on Fridays?".into() };
    Arc::clone(&rig.fleet).discuss_quiz_question(discuss).await.expect("joins it");
    let threads = rig.fleet.get_margin_threads(GetMarginThreads { session_id: id.clone(), document: "quiz-first-mate.json".into() }).await.unwrap();
    assert_eq!(threads.threads.len(), 1, "one thread on the question, from the page and the card alike");
    let thread = &threads.threads[0];
    assert_eq!((thread.anchor.block.as_deref(), thread.anchor.quote.as_str(), thread.gone), (Some("q-q1"), ASK, false));
    let view = waiting_quiz(&rig, &id).await.pop().and_then(|item| item.quiz).expect("the round");
    assert_eq!(view.questions[0].talk.iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["Why ask at all?", "And on Fridays?"]);

    // More like this on the second row is sent with his round, for the question the row names.
    let named = rows[1].strip_prefix("q-").expect("a row is q- and its question");
    let mut more = answer_of(named, &["No"]);
    more.more_like_this = true;
    let before = sent(&rig.rows(&id).await).len();
    answered(&rig, answering(&id, &sent_round.round, vec![more], QuizEnd::KeepGoing)).await;
    let said = sent(&rig.rows(&id).await);
    assert_eq!(said[before], format!("Quiz \"First mate\", round 1, answered.\n- {ASK} -> skipped\n- {START} -> No; more like this\nHe chose: Keep going."));
}

/// After Wrap up, Fleet tells the Job to write the summary with `quiz`'s `summary` field: a call with no questions only
/// sets the page's summary on the newest round, and asks him nothing. With no round yet, or with no summary, it is refused.
#[tokio::test]
async fn a_summary_with_no_questions_rewrites_the_page_and_opens_no_round() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let decoded: SendQuizRound = ipc::decode("a summary alone", br#"{"quiz":"First mate","summary":"It asks before it lands."}"#).expect("questions may be left out");
    assert!(decoded.questions.is_empty());

    let mut alone = round_of(&id, "First mate", Vec::new());
    alone.summary = Some("It asks before it lands.".into());
    assert!(refused(send_round(&rig, alone.clone()).await).contains("there is no round of First mate to summarise"));

    let sent_round = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.unwrap();
    answered(&rig, answering(&id, &sent_round.round, vec![answer_of("q1", &["Ask"])], QuizEnd::WrapUp)).await;
    let summed = send_round(&rig, alone).await.expect("a summary alone is kept");
    assert_eq!((summed.round.as_str(), summed.number), (sent_round.round.as_str(), 1), "it names the round it summarises");
    let page = page_in(&rig, &id, "quiz-first-mate.json");
    assert_eq!(words_of(&page, "summary-1"), ["It asks before it lands."]);
    assert_eq!(shape_of(&page)[1], (String::from("decisions"), "heading"));
    assert!(waiting_quiz(&rig, &id).await.is_empty(), "no round is open");

    assert!(refused(send_round(&rig, round_of(&id, "First mate", Vec::new())).await).contains("a round holds one to 4 questions, and this one holds 0"));
}

/// His Dismiss on a round ends the quiz with nothing answered: the Job is told not to ask it again unless he asks, the
/// item goes and stays gone, and an answer that claims to be a dismissal is refused.
#[tokio::test]
async fn dismissing_a_round_ends_the_quiz_and_tells_the_job() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let round = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.unwrap();
    let Err(Refusal::Unacceptable(why)) = Arc::clone(&rig.fleet).answer_quiz_round(answering(&id, &round.round, Vec::new(), QuizEnd::Dismissed)).await else {
        panic!("a dismissal is not an answer")
    };
    assert!(why.message.contains("a round is dismissed with dismiss_waiting"), "{}", why.message);
    let before = sent(&rig.rows(&id).await).len();

    let dismiss = ipc::DismissWaiting { session_id: id.clone(), item_id: format!("quiz:{}", round.round), reason: None, misread: false };
    Arc::clone(&rig.fleet).dismiss_waited(dismiss.clone()).await.expect("a quiz round is dismissed");
    let said = sent(&rig.rows(&id).await);
    assert_eq!(said.len(), before + 1);
    assert_eq!(said[before], "Quiz \"First mate\", round 1: He dismissed it without answering. The quiz is over: do not ask it again unless he asks.");
    assert!(waiting_quiz(&rig, &id).await.is_empty(), "the item goes and is not derived again");
    let page = page_in(&rig, &id, "quiz-first-mate.json");
    assert!(shape_of(&page).iter().all(|(id, _)| !id.starts_with("not-settled")), "dismissed is not wrapped up");
    assert!(Arc::clone(&rig.fleet).dismiss_waited(dismiss).await.is_err(), "dismissed once");
}

fn withdrawing(id: &SessionId, round: &str) -> WithdrawQuiz {
    WithdrawQuiz { round: round.into(), session_id: Some(id.clone()) }
}

/// The Job takes back a round it opened: only that round's item leaves its needs, the other stays, the Job is told
/// nothing since it withdrew it, and the quiz is not wrapped up. The id reads with or without its `quiz:` prefix.
#[tokio::test]
async fn withdrawing_one_of_two_open_rounds_takes_only_it_off_the_jobs_needs() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let one = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.unwrap();
    let two = send_round(&rig, round_of(&id, "First mate", vec![question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")])])).await.unwrap();
    assert_eq!(waiting_quiz(&rig, &id).await.len(), 2);
    let before = sent(&rig.rows(&id).await).len();

    let after = rig.fleet.withdraw_quiz(None, withdrawing(&id, &format!(" quiz:{} ", one.round))).await.expect("withdrawn");
    let left: Vec<&str> = after.waiting_for.iter().filter(|item| item.source == WaitingSource::Quiz).map(|item| item.id.as_str()).collect();
    assert_eq!(left, [format!("quiz:{}", two.round)], "{:?}", waits(&after));
    assert_eq!(waiting_quiz(&rig, &id).await.len(), 1, "it stays off the next read too");
    assert_eq!(sent(&rig.rows(&id).await).len(), before, "the job withdrew it, so it is told nothing");
    let page = page_in(&rig, &id, "quiz-first-mate.json");
    assert!(shape_of(&page).iter().all(|(id, _)| !id.starts_with("not-settled")), "withdrawn is not wrapped up");

    // The bare id reads the same, and the second round goes too.
    rig.fleet.withdraw_quiz(None, withdrawing(&id, &two.round)).await.expect("withdrawn by the bare id");
    assert!(waiting_quiz(&rig, &id).await.is_empty());
}

/// A round the Job did not open, one answered or withdrawn already, and one nobody opened are each refused in a sentence
/// with nothing changed.
#[tokio::test]
async fn withdrawing_a_round_that_is_not_the_jobs_or_not_open_is_refused_and_changes_nothing() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let other = rig.start().await;
    let open = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.unwrap();
    let answered_round = send_round(&rig, round_of(&id, "Second", vec![asks()])).await.unwrap();
    answered(&rig, answering(&id, &answered_round.round, vec![answer_of("q1", &["Ask"])], QuizEnd::KeepGoing)).await;
    let taken = send_round(&rig, round_of(&id, "Third", vec![asks()])).await.unwrap();
    rig.fleet.withdraw_quiz(None, withdrawing(&id, &taken.round)).await.expect("withdrawn once");

    for (who, round, what) in [
        (&other, open.round.as_str(), "another job's round"),
        (&id, "nothing", "an unknown id"),
        (&id, answered_round.round.as_str(), "an answered round"),
        (&id, taken.round.as_str(), "a withdrawn round"),
    ] {
        let Err(Refusal::Unacceptable(why)) = rig.fleet.withdraw_quiz(None, withdrawing(who, round)).await else {
            panic!("{what} is a 422")
        };
        assert_eq!(why.code, "fleet.quiz_withdraw_not_open", "{what}");
        assert!(!why.message.trim().is_empty(), "{what} says why");
    }
    let items = waiting_quiz(&rig, &id).await;
    assert_eq!(items.iter().map(|item| item.id.as_str()).collect::<Vec<_>>(), [format!("quiz:{}", open.round)], "the open round stays");
}
