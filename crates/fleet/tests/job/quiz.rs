//! The claim, written before the code: **a Job sends a quiz one round at a time with `quiz` and ends its turn. A
//! round that breaks a rule is refused with each broken part named; a good one answers its id and number. An open
//! round is one Needs you item, `quiz:<round>`, carrying the round, and it goes when he answers it. His answer is one
//! message to the Job. Fleet writes the quiz's page, a row a question with its buttons, which Wrap up marks for review,
//! and his Discuss on a question is a margin thread the Job answers in.**
//! `crates/ipc/operations/quiz.toml`, `answer_quiz_round.toml` and `discuss_quiz_question.toml`.

use std::path::PathBuf;
use std::sync::Arc;

use api::{HostedSessions, Margins, Refusal};
use ipc::{
    AnswerQuizRound, AnswerThread, DiscussQuizQuestion, GetMarginThreads, MarginState, QuizAnswer, QuizEnd, QuizOption, QuizQuestion, QuizRoundSent, QuizSaid,
    QuizSpeaker, SendQuizRound, SessionId, WaitingSource,
};

use fleet::session_host::document_page::actions_in;
use fleet_support::document_answers::{record_of, revision_kept, sent, waits};
use fleet_support::session_host::{rig_placing, Rig};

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

fn page_in(tree: &std::path::Path, name: &str) -> String {
    std::fs::read_to_string(tree.join(".armada/documents").join(name)).expect("the quiz's page")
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
    assert!(!tree.join(".armada/documents/quiz-landing.html").exists(), "a refusal writes no page");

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
    assert!(view.page.ends_with(".armada/documents/quiz-first-mate.html"), "{}", view.page);
    assert!(tree.join(".armada/documents/quiz-first-mate.html").is_file());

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
async fn the_page_has_a_decisions_row_a_question_with_its_buttons_and_wrap_up_marks_it_for_review() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
    let mut send = round_of(&id, "First mate", vec![asks(), question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")])]);
    send.summary = Some("It asks before it lands.\n\nIt does not start Jobs yet.".into());
    send.left = vec!["Which Jobs it may start".into(), "What it says <b>aloud</b>".into()];
    let sent_round = send_round(&rig, send).await.unwrap();
    let home = rig.fleet.page_home(id.as_str(), "quiz-first-mate.html");
    revision_kept(&rig, &id, &home, "1").await;

    // Open, the page already holds each question as a row, with nothing yet to press.
    let open = page_in(&tree, "quiz-first-mate.html");
    assert!(open.contains("<title>First mate quiz</title>") && open.contains("<h1>First mate quiz</h1>"), "{open}");
    assert!(open.contains(&format!("<tr><td>{ASK}</td><td></td><td>1</td></tr>")), "{open}");
    assert!(actions_in(&open).is_empty());
    assert!(!open.contains("armada-review"));

    let mut ask = answer_of("q1", &["Ask"]);
    ask.note = Some("on <Fridays>".into());
    let mut start = answer_of("q2", &[]);
    start.skipped = true;
    answered(&rig, answering(&id, &sent_round.round, vec![ask, start], QuizEnd::KeepGoing)).await;
    let kept = page_in(&tree, "quiz-first-mate.html");
    assert!(kept.contains(&format!("<td>{ASK}</td><td>Ask<br>Note: on &lt;Fridays&gt;<br><armada-action")), "{kept}");
    assert!(kept.contains(&format!("<td>{START}</td><td>Skipped<br><armada-action")), "{kept}");
    let actions = actions_in(&kept);
    assert_eq!(actions.iter().map(|one| (one.label.as_str(), one.act.as_str())).collect::<Vec<_>>().len(), 4);
    for who in ["q1", "q2"] {
        let labels: Vec<&str> = actions.iter().filter(|one| one.id.ends_with(&format!("-{who}"))).map(|one| one.label.as_str()).collect();
        assert_eq!(labels, ["Discuss", "More like this"], "{who}");
    }
    assert!(actions.iter().all(|one| one.act == "message" && !one.id.is_empty()));
    assert!(actions[0].row.starts_with(ASK), "{}", actions[0].row);
    // The summary is the page's first words, one paragraph a blank line, and he kept going, so no review and no list.
    assert!(kept.contains("</h1>\n<p>It asks before it lands.</p>\n<p>It does not start Jobs yet.</p>\n<h2>Decisions</h2>"), "{kept}");
    assert!(!kept.contains("armada-review") && !kept.contains("Not settled"), "{kept}");

    // Wrap up: the next round, answered with Wrap up, ends the quiz. It is one thing to review, and lists what is left.
    let mut next = round_of(&id, "First mate", vec![question(Some("q1"), ASK, &[("Ask", "A press"), ("Never", "A risk")])]);
    next.left = vec!["Which Jobs it may start".into(), "What it says <b>aloud</b>".into()];
    let last = send_round(&rig, next).await.unwrap();
    answered(&rig, answering(&id, &last.round, vec![answer_of("q1", &["Never"])], QuizEnd::WrapUp)).await;
    let wrapped = page_in(&tree, "quiz-first-mate.html");
    assert!(!wrapped.contains("armada-review"), "his answers are the decision; the page asks no Approve: {wrapped}");
    assert!(wrapped.contains("<h2>Not settled</h2>\n<ul>\n<li>Which Jobs it may start</li>\n<li>What it says &lt;b&gt;aloud&lt;/b&gt;</li>\n</ul>"), "{wrapped}");
    // The newest answer wins a question, under the round it was given in, and the summary stays until a new one replaces it.
    assert!(wrapped.contains(&format!("<td>{ASK}</td><td>Never<br>")) && wrapped.contains("</td><td>2</td></tr>"), "{wrapped}");
    assert!(wrapped.contains("<p>It asks before it lands.</p>"));
    assert!(!record_of(&rig, &id).await.waiting_for.iter().any(|one| one.source == WaitingSource::Document && one.id == format!("document:{home}")), "no Approve item");
}

#[tokio::test]
async fn a_round_with_no_summary_draws_none() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
    let mut blank = round_of(&id, "Quiet", vec![asks()]);
    blank.summary = Some("  \n\n ".into());
    send_round(&rig, blank).await.unwrap();
    let html = page_in(&tree, "quiz-quiet.html");
    assert!(html.contains("</h1>\n<h2>Decisions</h2>"), "no paragraph and no placeholder: {html}");

    // Blank lines between paragraphs draw no empty paragraph either.
    let mut spaced = round_of(&id, "Spaced", vec![asks()]);
    spaced.summary = Some("One.\n\n\n\n  \n\nTwo.".into());
    send_round(&rig, spaced).await.unwrap();
    let html = page_in(&tree, "quiz-spaced.html");
    assert!(html.contains("</h1>\n<p>One.</p>\n<p>Two.</p>\n<h2>Decisions</h2>"), "{html}");
}

#[tokio::test]
async fn his_words_on_a_question_open_a_margin_thread_the_job_answers_in_and_the_card_reads_it_as_talk() {
    let rig = rig_placing(None);
    let (id, _tree) = in_a_worktree(&rig).await;
    let sent_round = send_round(&rig, round_of(&id, "First mate", vec![asks(), question(Some("q2"), START, &[("No", "Slower"), ("Yes", "Surprises")])])).await.unwrap();
    let home = rig.fleet.page_home(id.as_str(), "quiz-first-mate.html");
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
    let threads = rig.fleet.get_margin_threads(GetMarginThreads { session_id: id.clone(), document: "quiz-first-mate.html".into() }).await.unwrap();
    assert_eq!(threads.threads.len(), 1);
    let thread = &threads.threads[0];
    assert_eq!((thread.anchor.quote.as_str(), thread.state, thread.gone), (ASK, MarginState::Open, false));
    assert_eq!(sent(&rig.rows(&id).await).len(), before + 1, "the Job is told once");

    let answer = AnswerThread { session_id: Some(id.clone()), thread: thread.id.clone(), text: "Because a bad merge costs more.".into() };
    Arc::clone(&rig.fleet).answer_thread(None, answer).await.unwrap();
    // A second word joins the open thread rather than opening another.
    Arc::clone(&rig.fleet).discuss_quiz_question(discuss("And on Fridays?")).await.unwrap();
    let threads = rig.fleet.get_margin_threads(GetMarginThreads { session_id: id.clone(), document: "quiz-first-mate.html".into() }).await.unwrap();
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

/// After Wrap up, Fleet tells the Job to write the summary with `quiz`'s `summary` field: a call with no questions only
/// sets the page's summary on the newest round, and asks him nothing. With no round yet, or with no summary, it is refused.
#[tokio::test]
async fn a_summary_with_no_questions_rewrites_the_page_and_opens_no_round() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
    let decoded: SendQuizRound = ipc::decode("a summary alone", br#"{"quiz":"First mate","summary":"It asks before it lands."}"#).expect("questions may be left out");
    assert!(decoded.questions.is_empty());

    let mut alone = round_of(&id, "First mate", Vec::new());
    alone.summary = Some("It asks before it lands.".into());
    assert!(refused(send_round(&rig, alone.clone()).await).contains("there is no round of First mate to summarise"));

    let sent_round = send_round(&rig, round_of(&id, "First mate", vec![asks()])).await.unwrap();
    answered(&rig, answering(&id, &sent_round.round, vec![answer_of("q1", &["Ask"])], QuizEnd::WrapUp)).await;
    let summed = send_round(&rig, alone).await.expect("a summary alone is kept");
    assert_eq!((summed.round.as_str(), summed.number), (sent_round.round.as_str(), 1), "it names the round it summarises");
    let page = page_in(&tree, "quiz-first-mate.html");
    assert!(page.contains("</h1>\n<p>It asks before it lands.</p>\n<h2>Decisions</h2>"), "{page}");
    assert!(waiting_quiz(&rig, &id).await.is_empty(), "no round is open");

    assert!(refused(send_round(&rig, round_of(&id, "First mate", Vec::new())).await).contains("a round holds one to 4 questions, and this one holds 0"));
}

/// His Dismiss on a round ends the quiz with nothing answered: the Job is told not to ask it again unless he asks, the
/// item goes and stays gone, and an answer that claims to be a dismissal is refused.
#[tokio::test]
async fn dismissing_a_round_ends_the_quiz_and_tells_the_job() {
    let rig = rig_placing(None);
    let (id, tree) = in_a_worktree(&rig).await;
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
    assert!(!page_in(&tree, "quiz-first-mate.html").contains("armada-review"));
    assert!(Arc::clone(&rig.fleet).dismiss_waited(dismiss).await.is_err(), "dismissed once");
}
