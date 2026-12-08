//! Whether an agent's waiting item repeats a question the person has not answered, which Bridge
//! keeps in Needs you as the question that lapsed (`lapsed_question`, `handoff_answers.rs`).
//!
//! **A question nobody answered in time stays in his Needs you, kept whole**, and his answer comes
//! to the agent as a message. An agent told to say what it waited on lists it again, so
//! `waiting_for` refuses the repeat and a read leaves off one kept before this rule.

use std::collections::BTreeSet;

use ipc::{AskedQuestion, Instant, SessionAskState, SessionRow, SessionVoice, WaitingAct, WaitingActKind, WaitingItem, WaitingOption, WaitingSource};

use super::handoff_answers::ANSWERED_LATER;

/// How a lapsed question's item id begins: `lapsed:<ask row>#<n>`.
const LAPSED_PREFIX: &str = "lapsed:";

/// One question that lapsed, with the ask row it was asked in and its place in that ask.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LapsedOne {
    pub row: String,
    pub at: usize,
    pub asked: AskedQuestion,
    /// When it was asked.
    pub since: Instant,
}

impl LapsedOne {
    /// Its item id in his Needs you.
    pub fn item_id(&self) -> String {
        format!("{LAPSED_PREFIX}{}#{}", self.row, self.at)
    }

    /// Its item in his Needs you, as an open card's question is one (`ask_cards::card_items`), so every list that
    /// reads `waiting_for` lists it with its options: To review on his phone, For you on the Mac.
    pub fn item(&self) -> WaitingItem {
        WaitingItem {
            order: 0,
            why: String::new(),
            approves: false,
            id: self.item_id(),
            text: self.asked.question.clone(),
            since: self.since.clone(),
            source: WaitingSource::LapsedAsk,
            act: Some(WaitingAct { kind: WaitingActKind::Answer, target: self.row.clone(), on: None }),
            options: self
                .asked
                .options
                .iter()
                .map(|choice| WaitingOption {
                    label: choice.label.clone(),
                    description: Some(choice.description.clone()).filter(|said| !said.trim().is_empty()),
                    picture: None,
                })
                .collect(),
            steps: Vec::new(),
            place: None,
            confirmed: false,
            holders: Vec::new(),
            creating_since: None,
            create_refused: None,
            artifact: None,
            goal_met: None,
            done: None,
            quiz: None,
            read: None,
            about_jobs: Vec::new(),
            area: None,
            check_leftovers: None,
            check_ask: None,
            first_mate: None,
        }
    }
}

/// What the Job is sent for his answer to the lapsed `question`: the line the Job page's deck sends, which clears it.
pub fn answer_line(question: &str, answer: &str) -> String {
    format!("{ANSWERED_LATER} \"{question}\": {answer}")
}

/// Whether `text`, a message of his, answers `question`: one of its lines opens as the Job page's deck words it, or
/// it is his answer to an item titled with the question (`Re: <question>`, as `answer_waiting` words it). On 30 Nov
/// 2026 a Job listed its three timed-out questions again as items, he answered those, and the originals stood.
fn answers(text: &str, question: &str) -> bool {
    let opening = answer_line(question, "");
    text.lines().any(|line| line.starts_with(opening.as_str()))
        || text.lines().next().is_some_and(|first| first.trim_end() == format!("Re: {question}"))
}

/// The questions of every ask that nobody answered in time, that was refused, or that was kept (because he was
/// walking a page, or nobody answered inside the hold), oldest first. **A kept one outlasts what he says**: only a
/// message that answers that question clears it, so answering one of several from Needs you leaves the rest. A
/// refused or unanswered one is cleared by anything he says after it, and a question asked again later is left to
/// the later ask. Pocket's `lapsedOf` (`apps/pocket/src/kit/screens/sessions-wire.ts`) is the same rule: keep the
/// two in step.
pub fn lapsed_asks(rows: &[SessionRow]) -> Vec<LapsedOne> {
    let mut said = false;
    let mut later = BTreeSet::new();
    let mut answered: Vec<&str> = Vec::new();
    let mut lapsed = Vec::new();
    for row in rows.iter().rev() {
        match row {
            SessionRow::Message { from: SessionVoice::You, text, .. } => {
                answered.push(text);
                said = true;
            }
            SessionRow::Ask { id, at: since, ask, state, .. } if !ask.questions.is_empty() => {
                let kept = *state == SessionAskState::Kept
                    || (!said && matches!(state, SessionAskState::Unanswered | SessionAskState::Refused));
                for (at, asked) in ask.questions.iter().enumerate().rev() {
                    let heard = answered.iter().any(|text| answers(text, &asked.question));
                    if kept && !heard && !later.contains(&asked.question) {
                        lapsed.push(LapsedOne { row: id.clone(), at, asked: asked.clone(), since: since.clone() });
                    }
                    later.insert(asked.question.clone());
                }
            }
            _ => {}
        }
    }
    lapsed.reverse();
    lapsed
}

/// Whether an item repeats one of `questions`: the same set of at least two option labels, or the
/// question's own words as its text.
pub fn repeats_lapsed(text: &str, labels: &[&str], questions: &[AskedQuestion]) -> bool {
    let labels: BTreeSet<&str> = labels.iter().map(|label| label.trim()).collect();
    questions.iter().any(|asked| {
        let offered: BTreeSet<&str> = asked.options.iter().map(|option| option.label.trim()).collect();
        text.trim() == asked.question.trim() || (labels.len() >= 2 && labels == offered)
    })
}

/// The id of the agent's open item that `questions`, an AskUserQuestion's, repeat: [`repeats_lapsed`] read the
/// other way round. On 2 Dec 2026 a Job asked a kept item again in other words, with the same options, and he got
/// two cards for one question.
pub fn repeated_item<'a>(questions: &[AskedQuestion], kept: &'a [store::KeptWaiting], dismissed: &[String]) -> Option<&'a str> {
    kept.iter()
        .filter(|item| !dismissed.contains(&item.item_id))
        .find(|item| {
            let labels: Vec<&str> = item.options.iter().map(String::as_str).collect();
            repeats_lapsed(&item.text, &labels, questions)
        })
        .map(|item| item.item_id.as_str())
}

/// What the agent reads when its question is refused for repeating an item on its list.
pub fn repeated_item_refusal(id: &str) -> String {
    format!(
        "Refused: this question repeats item \"{id}\" on your waiting_for list, which Fleet kept. It is \
         already asked, and the answer comes to you as a message. Wait for it and do not ask again."
    )
}

/// What the agent reads when its list is refused for repeating a question that lapsed.
pub fn lapsed_item_refusal(id: &str) -> String {
    format!(
        "Refused: item \"{id}\" repeats the question you asked with AskUserQuestion that nobody \
         answered in time. It is already in his Needs you, kept from that call, and his answer comes \
         to you as a message. Do not list it in waiting_for. Call waiting_for again without the item."
    )
}
