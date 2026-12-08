//! A quiz a Job runs through Fleet: the `quiz` act sends one round and the Job ends its turn, the round is one item on
//! his Needs you list, and `answer_quiz_round` is what he presses to send it back. **Rounds live in the store**
//! (`store::KeptQuizRound`), so a restart derives the item again and loses nothing. Fleet writes the quiz's page
//! (`quiz_page`) as a block document, and his talk on one question is a margin thread on that question's row of it. `crates/ipc/operations/quiz.toml`
//! and its two neighbours are the contract.

use std::sync::Arc;

use api::Refusal;
use ipc::{
    AnswerQuizRound, CommentMargin, DiscussQuizQuestion, Instant, MarginAnchor, MarginOn, MarginState, QuizAnswer, QuizEnd, QuizQuestion,
    QuizQuestionView, QuizRoundSent, QuizSaid, QuizSpeaker, QuizView, SendQuizRound, SessionRecord, WaitingAct, WaitingActKind, WaitingItem,
    WaitingSource, WireError,
};
use store::{KeptMarginThread, KeptQuizRound};

use super::margin_rounds::state_of;
use super::quiz_page::{document_of, file_name, row_ids, PageRow, QuizPage};
use crate::daemon::Fleet;

/// A round that breaks a rule. A 422.
const QUIZ_REFUSED: &str = "fleet.quiz_refused";
/// A call that places no job. A 422.
const QUIZ_UNNAMED: &str = "fleet.quiz_unnamed";
/// A round or question the job has none of. A 404.
const QUIZ_UNKNOWN: &str = "fleet.quiz_unknown";
/// A round answered already, or being answered by another press. A 409.
const QUIZ_SETTLED: &str = "fleet.quiz_settled";
/// Discuss with no words. A 422.
const QUIZ_DISCUSS_BLANK: &str = "fleet.quiz_discuss_blank";
/// The page would not keep. A 500.
const QUIZ_UNKEPT: &str = "fleet.quiz_unkept";
/// A round to withdraw that is not open on this job. A 422.
const QUIZ_WITHDRAW_NOT_OPEN: &str = "fleet.quiz_withdraw_not_open";
/// Quizzes are switched off in Settings (`features.quizzes`). A 422.
const QUIZZES_OFF: &str = "fleet.quizzes_off";

/// The id of a round's item: `quiz:<round>`.
pub const QUIZ_ITEM_PREFIX: &str = "quiz:";

/// What `quiz` tells the Job once the round is kept.
const SENT_NEXT: &str = "End your turn; Fleet tells you when he sends the round.";
/// What the Job is told when he dismisses a round.
const DISMISSED_TOLD: &str = "He dismissed it without answering. The quiz is over: do not ask it again unless he asks.";
/// What a summary alone answers: nothing waits on him.
const SUMMED_NEXT: &str = "The summary is on the quiz's page; nothing waits on him.";

const MOST_QUESTIONS: usize = 4;
const FEWEST_OPTIONS: usize = 2;
const MOST_OPTIONS: usize = 4;

/// Every rule `send` breaks, each as a clause that names where.
fn refusals(send: &SendQuizRound) -> Vec<String> {
    let mut broken = Vec::new();
    if send.quiz.trim().is_empty() {
        broken.push(String::from("the quiz has no title"));
    }
    let summary_alone = send.questions.is_empty() && send.summary.as_deref().is_some_and(|summary| !summary.trim().is_empty());
    if (send.questions.is_empty() && !summary_alone) || send.questions.len() > MOST_QUESTIONS {
        broken.push(format!("a round holds one to {MOST_QUESTIONS} questions, and this one holds {}", send.questions.len()));
    }
    let mut seen: Vec<&str> = Vec::new();
    for (at, question) in send.questions.iter().enumerate() {
        let number = at + 1;
        if question.question.trim().is_empty() {
            broken.push(format!("question {number} has no words"));
        } else if !question.question.trim_end().ends_with('?') {
            broken.push(format!("question {number} (\"{}\") must end with ?", question.question.trim()));
        }
        if let Some(id) = question.id.as_deref().map(str::trim).filter(|id| !id.is_empty()) {
            if seen.contains(&id) {
                broken.push(format!("question {number} repeats the id \"{id}\" of another question in the round"));
            }
            seen.push(id);
        }
        if question.options.len() < FEWEST_OPTIONS || question.options.len() > MOST_OPTIONS {
            broken.push(format!("question {number} has {} options, and holds {FEWEST_OPTIONS} to {MOST_OPTIONS}", question.options.len()));
        }
        for (place, option) in question.options.iter().enumerate() {
            if option.label.trim().is_empty() {
                broken.push(format!("question {number}, option {} has no label", place + 1));
            }
            if option.cost.trim().is_empty() {
                broken.push(format!("question {number}, option {} has no cost", place + 1));
            }
        }
    }
    broken
}

/// `words` with each run of whitespace one space.
fn squeezed(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn questions_of(round: &KeptQuizRound) -> Vec<QuizQuestion> {
    ipc::decode("a quiz round's questions", round.questions.as_bytes()).unwrap_or_default()
}

fn topics_of(round: &KeptQuizRound) -> Vec<String> {
    ipc::decode("a quiz round's topics left", round.left.as_bytes()).unwrap_or_default()
}

fn answers_of(round: &KeptQuizRound) -> Vec<QuizAnswer> {
    round.answers.as_deref().and_then(|kept| ipc::decode("a quiz round's answers", kept.as_bytes()).ok()).unwrap_or_default()
}

fn end_of(round: &KeptQuizRound) -> Option<QuizEnd> {
    round.ending.as_deref().and_then(|kept| ipc::decode("how a quiz round ended", kept.as_bytes()).ok())
}

/// The Decisions table's rows: each question once, in the order first asked, under its newest wording and with its
/// newest answer.
fn rows_of(rounds: &[KeptQuizRound]) -> Vec<PageRow> {
    let mut rows: Vec<PageRow> = Vec::new();
    for round in rounds {
        let answers = answers_of(round);
        for question in questions_of(round) {
            let id = question.id.clone().unwrap_or_default();
            let answer = round.answered_at.is_some().then(|| answers.iter().find(|one| one.question == id).cloned()).flatten();
            let answered = round.answered_at.is_some();
            match rows.iter_mut().find(|row| row.id == id) {
                Some(row) => {
                    row.question = question.question.clone();
                    if answered {
                        row.answer = Some(answer.unwrap_or_else(|| skipped(&id)));
                        row.round = round.number;
                    }
                }
                None => rows.push(PageRow {
                    id: id.clone(),
                    question: question.question.clone(),
                    answer: answered.then(|| answer.unwrap_or_else(|| skipped(&id))),
                    round: round.number,
                }),
            }
        }
    }
    rows
}

/// What a question he sent no answer for reads as.
fn skipped(question: &str) -> QuizAnswer {
    QuizAnswer { question: question.to_string(), chosen: Vec::new(), other: None, note: None, skipped: true, more_like_this: false }
}

/// What the Job is sent for an answered round, in plain lines.
fn answered_words(round: &KeptQuizRound, answers: &[QuizAnswer], end: &QuizEnd) -> String {
    let mut lines = vec![format!("Quiz \"{}\", round {}, answered.", round.quiz, round.number)];
    for question in questions_of(round) {
        let id = question.id.clone().unwrap_or_default();
        let mut parts: Vec<String> = Vec::new();
        match answers.iter().find(|one| one.question == id) {
            Some(answer) => {
                if !answer.chosen.is_empty() {
                    parts.push(answer.chosen.join(", "));
                }
                parts.extend(answer.other.iter().map(|other| format!("Other: {other}")));
                parts.extend(answer.note.iter().map(|note| format!("note: {note}")));
                if answer.skipped {
                    parts.push(String::from("skipped"));
                }
                if answer.more_like_this {
                    parts.push(String::from("more like this"));
                }
            }
            None => parts.push(String::from("skipped")),
        }
        if parts.is_empty() {
            parts.push(String::from("no answer"));
        }
        lines.push(format!("- {} -> {}", question.question, parts.join("; ")));
    }
    lines.push(match end {
        QuizEnd::KeepGoing => String::from("He chose: Keep going."),
        QuizEnd::WrapUp => String::from("He chose: Wrap up. The quiz is over; write the summary with the quiz act's summary field or end it."),
        QuizEnd::Other { text } => format!("He said: {}", text.trim()),
        QuizEnd::Dismissed => DISMISSED_TOLD.to_string(),
    });
    lines.join("\n")
}

/// The Discuss talk on `question`: the messages of the newest thread on that wording of it, oldest first.
fn talk_of(threads: &[KeptMarginThread], document: &str, question: &str) -> Vec<QuizSaid> {
    let on_it = |thread: &&KeptMarginThread| thread.document == document && thread.quote == question;
    let thread = threads.iter().filter(on_it).rfind(|thread| state_of(&thread.state) != MarginState::Settled).or_else(|| threads.iter().filter(on_it).next_back());
    thread
        .map(|thread| {
            thread
                .messages
                .iter()
                .map(|message| QuizSaid { by: if message.voice == "you" { QuizSpeaker::You } else { QuizSpeaker::Agent }, text: message.text.clone() })
                .collect()
        })
        .unwrap_or_default()
}

/// The ids this quiz has already given its questions, so one Fleet fills is new.
fn known_ids(rounds: &[KeptQuizRound]) -> Vec<String> {
    rounds.iter().flat_map(questions_of).filter_map(|question| question.id).collect()
}

impl Fleet {
    /// The Needs you items of the Job's open rounds, one each, oldest first. `rounds` are the open ones and `threads` the
    /// Job's margin threads, which hold each question's talk.
    pub(super) fn quiz_items(&self, session: &str, rounds: &[KeptQuizRound], threads: &[KeptMarginThread]) -> Vec<WaitingItem> {
        // Switched off, a kept round stays kept and is not raised; it is raised again once quizzes are on.
        if !self.quizzes_on() {
            return Vec::new();
        }
        rounds
            .iter()
            .filter(|round| round.answered_at.is_none())
            .map(|round| {
                let name = file_name(&round.quiz);
                let id = format!("{QUIZ_ITEM_PREFIX}{}", round.id);
                let questions = questions_of(round)
                    .into_iter()
                    .map(|question| QuizQuestionView {
                        id: question.id.clone().unwrap_or_default(),
                        talk: talk_of(threads, &name, &question.question),
                        question: question.question,
                        header: question.header,
                        multi: question.multi,
                        options: question.options,
                    })
                    .collect();
                WaitingItem {
                    order: 0,
                    why: String::new(),
                    approves: false,
                    text: format!("Quiz: {}, round {}", round.quiz, round.number),
                    since: Instant::carried(&round.asked_at),
                    source: WaitingSource::Quiz,
                    act: Some(WaitingAct { kind: WaitingActKind::Answer, target: id.clone(), on: None }),
                    options: Vec::new(),
                    steps: Vec::new(),
                    place: None,
                    confirmed: false,
                    holders: Vec::new(),
                    creating_since: None,
                    create_refused: None,
                    artifact: None,
                    goal_met: None,
                    done: None,
                    quiz: Some(QuizView {
                        round: round.id.clone(),
                        quiz: round.quiz.clone(),
                        number: round.number,
                        page: self.page_home(session, &name),
                        questions,
                        left: topics_of(round),
                        wrap_pick: round.wrap_pick,
                    }),
                    check_leftovers: None,
                    check_ask: None,
                    id,
                    read: None,
                    about_jobs: Vec::new(),
                    area: None,
                    first_mate: None,
                }
            })
            .collect()
    }

    /// `quiz`: keep the round, write the quiz's page, and tell the Job to end its turn. **Nothing is kept for a refusal.**
    pub async fn quiz_round_sent(self: Arc<Self>, caller: Option<api::Caller>, send: SendQuizRound) -> Result<QuizRoundSent, Refusal> {
        if !self.quizzes_on() {
            return Err(self.hosted_refusal(QUIZZES_OFF, "quizzes are switched off in Settings, so the round was not sent: ask in your reply instead"));
        }
        let broken = refusals(&send);
        if !broken.is_empty() {
            return Err(self.hosted_refusal(QUIZ_REFUSED, &format!("the round is refused: {}", broken.join("; "))));
        }
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| send.session_id.as_ref().map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(QUIZ_UNNAMED, "a quiz round needs a job to go to, and this call places none"))?;
        self.session_and_hosting(&id).await?;
        let title = squeezed(&send.quiz);
        let earlier = self.store().lock().await.quiz_rounds(&id, Some(&title), false).map_err(|why| self.ledger_fault(why))?;
        // No questions, only a summary: it goes on the newest round, and nothing is asked.
        if send.questions.is_empty() {
            let Some(newest) = earlier.last() else {
                return Err(self.hosted_refusal(QUIZ_REFUSED, &format!("the round is refused: there is no round of {title} to summarise")));
            };
            let summary = send.summary.as_deref().map(str::trim).unwrap_or_default();
            self.store().lock().await.sum_up_quiz_round(&id, &newest.id, summary).map_err(|why| self.ledger_fault(why))?;
            self.quiz_page_kept(&id, &title).await;
            let _ = self.published_hosted(&id).await;
            return Ok(QuizRoundSent { round: newest.id.clone(), number: newest.number, next: SUMMED_NEXT.to_string() });
        }
        // A question the Job left unnamed is given the next free `q<n>`.
        let mut used = known_ids(&earlier);
        let mut next = used.len();
        let questions: Vec<QuizQuestion> = send
            .questions
            .into_iter()
            .map(|question| {
                let given = question.id.as_deref().map(str::trim).filter(|given| !given.is_empty()).map(str::to_string);
                let named = given.unwrap_or_else(|| loop {
                    next += 1;
                    let made = format!("q{next}");
                    if !used.contains(&made) {
                        break made;
                    }
                });
                used.push(named.clone());
                QuizQuestion {
                    id: Some(named),
                    question: squeezed(&question.question),
                    header: squeezed(&question.header),
                    multi: question.multi,
                    options: question
                        .options
                        .into_iter()
                        .map(|option| ipc::QuizOption { label: squeezed(&option.label), cost: squeezed(&option.cost) })
                        .collect(),
                }
            })
            .collect();
        let left: Vec<String> = send.left.iter().map(|topic| squeezed(topic)).filter(|topic| !topic.is_empty()).collect();
        let unkept = |why: ipc::Unencodable| self.hosted_fault(QUIZ_UNKEPT, &format!("the round could not be kept: {why}"));
        let new = KeptQuizRound {
            id: self.mint().ulid().as_str().to_lowercase(),
            quiz: title.clone(),
            number: 0,
            questions: ipc::encode(&questions).map_err(unkept)?,
            left: ipc::encode(&left).map_err(unkept)?,
            wrap_pick: send.wrap_pick,
            summary: send.summary.map(|summary| summary.trim().to_string()).filter(|summary| !summary.is_empty()),
            asked_at: self.instant().as_str().to_string(),
            answered_at: None,
            answers: None,
            ending: None,
        };
        let kept = self.store().lock().await.keep_quiz_round(&id, &new).map_err(|why| self.ledger_fault(why))?;
        self.quiz_page_kept(&id, &title).await;
        let _ = self.published_hosted(&id).await;
        Ok(QuizRoundSent { round: kept.id, number: kept.number, next: SENT_NEXT.to_string() })
    }

    /// His Dismiss on a round's item: the Job is told first, so a send that fails leaves the round open, then the round is
    /// kept as ended with nothing answered and the page is written again. The quiz is over.
    pub async fn quiz_round_dismissed(self: &Arc<Self>, id: &str, item: &str) -> Result<(), Refusal> {
        let named = item.strip_prefix(QUIZ_ITEM_PREFIX).unwrap_or(item).to_string();
        let round = self.store().lock().await.quiz_round(id, &named).map_err(|why| self.ledger_fault(why))?;
        let Some(round) = round.filter(|round| round.answered_at.is_none()) else { return Err(self.settled_already()) };
        self.told_as_him(id, format!("Quiz \"{}\", round {}: {DISMISSED_TOLD}", round.quiz, round.number)).await?;
        let unkept = |why: ipc::Unencodable| self.hosted_fault(QUIZ_UNKEPT, &format!("the dismissal could not be kept: {why}"));
        let (answers, ending) = (ipc::encode(&Vec::<QuizAnswer>::new()).map_err(unkept)?, ipc::encode(&QuizEnd::Dismissed).map_err(unkept)?);
        let at = self.instant().as_str().to_string();
        self.store().lock().await.answer_quiz_round(id, &round.id, &at, &answers, &ending).map_err(|why| self.ledger_fault(why))?;
        self.quiz_page_kept(id, &round.quiz).await;
        Ok(())
    }

    /// `withdraw_quiz`: the Job takes back an open round of its own. The round is kept as ended with nothing answered, as
    /// his Dismiss keeps it, and the Job is sent nothing since it withdrew it. **Only an open round of this job**, placed
    /// by the connection as `quiz` places it.
    pub async fn quiz_round_withdrawn(&self, caller: Option<api::Caller>, withdraw: ipc::WithdrawQuiz) -> Result<SessionRecord, Refusal> {
        let named = withdraw.round.trim().strip_prefix(QUIZ_ITEM_PREFIX).unwrap_or(withdraw.round.trim()).trim().to_string();
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| withdraw.session_id.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(QUIZ_UNNAMED, "a quiz round to withdraw needs a job, and this call places none"))?;
        if self.store().lock().await.session(&id).map_err(|why| self.ledger_fault(why))?.is_none() {
            return Err(self.hosted_refusal(QUIZ_UNNAMED, "a quiz round to withdraw needs a job Fleet knows"));
        }
        let not_open = || {
            self.hosted_refusal(
                QUIZ_WITHDRAW_NOT_OPEN,
                &format!("this job has no open quiz round {named}. Name the round id quiz gave you, for a round not yet answered, dismissed or withdrawn"),
            )
        };
        // Held as an answer holds it, so his answer and this cannot both settle the round.
        let _settling = self.hosts().settling(&id, &format!("{QUIZ_ITEM_PREFIX}{named}")).ok_or_else(not_open)?;
        let round = self.store().lock().await.quiz_round(&id, &named).map_err(|why| self.ledger_fault(why))?;
        let Some(round) = round.filter(|round| round.answered_at.is_none()) else { return Err(not_open()) };
        let unkept = |why: ipc::Unencodable| self.hosted_fault(QUIZ_UNKEPT, &format!("the withdrawal could not be kept: {why}"));
        let (answers, ending) = (ipc::encode(&Vec::<QuizAnswer>::new()).map_err(unkept)?, ipc::encode(&QuizEnd::Dismissed).map_err(unkept)?);
        let at = self.instant().as_str().to_string();
        let kept = self.store().lock().await.answer_quiz_round(&id, &round.id, &at, &answers, &ending).map_err(|why| self.ledger_fault(why))?;
        if !kept {
            return Err(not_open());
        }
        self.quiz_page_kept(&id, &round.quiz).await;
        self.published_hosted(&id).await
    }

    /// `answer_quiz_round`: keep his answers and how he ended the round, rewrite the page, and tell the Job in one
    /// message. **The message goes first**, so a Job that cannot be told leaves the round open. Wrap up marks the page
    /// as one thing to review.
    pub async fn quiz_round_answered(self: Arc<Self>, said: AnswerQuizRound) -> Result<SessionRecord, Refusal> {
        let id = said.session_id.as_str().trim().to_string();
        let raised = |code: &'static str, why: String, make: fn(WireError) -> Refusal| make(WireError::raised(code, why, self.run_id()));
        let settled = |why: String| raised(QUIZ_SETTLED, why, Refusal::IllegalMove);
        self.session_and_hosting(&id).await?;
        let named = said.round.trim().strip_prefix(QUIZ_ITEM_PREFIX).unwrap_or(said.round.trim()).to_string();
        let _settling = self
            .hosts()
            .settling(&id, &format!("{QUIZ_ITEM_PREFIX}{named}"))
            .ok_or_else(|| settled(format!("round {named} is being answered now")))?;
        let round = self.store().lock().await.quiz_round(&id, &named).map_err(|why| self.ledger_fault(why))?;
        let Some(round) = round else {
            return Err(raised(QUIZ_UNKNOWN, format!("job {id} has no quiz round {named}"), Refusal::NotFound));
        };
        if round.answered_at.is_some() {
            return Err(settled(format!("round {} of \"{}\" is answered already", round.number, round.quiz)));
        }
        let questions = questions_of(&round);
        let mut broken: Vec<String> = said
            .answers
            .iter()
            .filter(|answer| !questions.iter().any(|question| question.id.as_deref() == Some(answer.question.as_str())))
            .map(|answer| format!("answer to \"{}\" is to no question of this round", answer.question))
            .collect();
        if let QuizEnd::Other { text } = &said.end {
            if text.trim().is_empty() {
                broken.push(String::from("the round's end says nothing"));
            }
        }
        if said.end == QuizEnd::Dismissed {
            broken.push(String::from("a round is dismissed with dismiss_waiting, not answered as dismissed"));
        }
        if !broken.is_empty() {
            return Err(self.hosted_refusal(QUIZ_REFUSED, &format!("the answer is refused: {}", broken.join("; "))));
        }
        let text = answered_words(&round, &said.answers, &said.end);
        self.told_as_him(&id, text).await?;
        let unkept = |why: ipc::Unencodable| self.hosted_fault(QUIZ_UNKEPT, &format!("the answers could not be kept: {why}"));
        let (answers, ending) = (ipc::encode(&said.answers).map_err(unkept)?, ipc::encode(&said.end).map_err(unkept)?);
        let at = self.instant().as_str().to_string();
        let kept = self.store().lock().await.answer_quiz_round(&id, &round.id, &at, &answers, &ending).map_err(|why| self.ledger_fault(why))?;
        if !kept {
            return Err(settled(format!("round {} of \"{}\" is answered already", round.number, round.quiz)));
        }
        self.ideas_shaped_by_quiz(&id).await;
        self.quiz_page_kept(&id, &round.quiz).await;
        self.published_hosted(&id).await
    }

    /// `discuss_quiz_question`: his words on one question, as a margin thread on that question's row of the quiz's page.
    /// **The thread opens with the question as its quote**, or his words join the open one, and the Job answers with
    /// `answer_thread` as it does on any page.
    pub async fn quiz_question_discussed(self: Arc<Self>, said: DiscussQuizQuestion) -> Result<SessionRecord, Refusal> {
        let id = said.session_id.as_str().trim().to_string();
        let raised = |code: &'static str, why: String, make: fn(WireError) -> Refusal| make(WireError::raised(code, why, self.run_id()));
        if said.text.trim().is_empty() {
            return Err(raised(QUIZ_DISCUSS_BLANK, String::from("Discuss says something"), Refusal::Unacceptable));
        }
        self.session_and_hosting(&id).await?;
        let named = said.round.trim().strip_prefix(QUIZ_ITEM_PREFIX).unwrap_or(said.round.trim()).to_string();
        let round = self.store().lock().await.quiz_round(&id, &named).map_err(|why| self.ledger_fault(why))?;
        let question = round
            .as_ref()
            .and_then(|round| questions_of(round).into_iter().find(|question| question.id.as_deref() == Some(said.question.trim())));
        let (Some(round), Some(question)) = (round, question) else {
            return Err(raised(QUIZ_UNKNOWN, format!("job {id} has no question {} in quiz round {named}", said.question.trim()), Refusal::NotFound));
        };
        let document = file_name(&round.quiz);
        let threads = self.store().lock().await.margin_threads(&id, Some(&document)).map_err(|why| self.ledger_fault(why))?;
        let open = threads.iter().rfind(|thread| thread.quote == question.question && state_of(&thread.state) != MarginState::Settled);
        // The thread is on the question's row of the page, as Discuss on the row opens it.
        let rounds = self.store().lock().await.quiz_rounds(&id, Some(&round.quiz), false).map_err(|why| self.ledger_fault(why))?;
        let rows = rows_of(&rounds);
        let block = rows.iter().position(|row| Some(row.id.as_str()) == question.id.as_deref()).and_then(|at| row_ids(&rows).get(at).cloned());
        let on = match open {
            Some(thread) => MarginOn::Thread { thread: thread.id.clone() },
            None => MarginOn::Passage { anchor: MarginAnchor { quote: question.question.clone(), block, section: None, plan: None } },
        };
        Arc::clone(&self).margin_commented(CommentMargin { session_id: said.session_id, document, on, text: said.text, hold: false }).await?;
        self.published_hosted(&id).await
    }

    /// The quiz's page, written from its rounds as a block document and kept as its next revision, as a `write_document`
    /// revision is: nothing in the Job's checkout. A page that could not be kept is left as it was.
    async fn quiz_page_kept(&self, id: &str, quiz: &str) {
        let rounds = self.store().lock().await.quiz_rounds(id, Some(quiz), false).unwrap_or_default();
        let Some(newest) = rounds.last() else { return };
        let rows = rows_of(&rounds);
        let summary = rounds.iter().rev().find_map(|round| round.summary.clone());
        let left = topics_of(newest);
        let ended = newest.answered_at.is_some() && end_of(newest) == Some(QuizEnd::WrapUp);
        let document = document_of(&QuizPage { title: quiz, summary: summary.as_deref(), rows: &rows, left: &left, ended });
        let home = self.page_home(id, &file_name(quiz));
        let Ok(Some(revisions)) = self.blocks_revision_kept(id, &home, &document).await else { return };
        // His page, as his Edit's is: no word to the Job about it. **It never asks him**, so a gate waiting on a document
        // is not closed by a quiz: his answers to its rounds are what he decided.
        let _ = self.blocks_kept(id, &home, &document, &revisions, false, false).await;
    }
}
