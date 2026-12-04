//! A person's answer to a retro item by starting a Session on it, filing an issue for it or keeping its line.
//! `docs/concepts/retro.md`, *Agree and disagree*.
//!
//! `agreeing` and `session_agreeing` have the rules and these are they, for the
//! act that starts a hosted Session. **The brief
//! is sent at once**, by the road a person's first message takes, so the
//! process starts and the turn runs under the rules any message is under.
//! Starting it is Fleet's (`retro::lessons`); the item's reads and writes
//! are here.
//!
//! **The first press wins, and the write is the claim.** The item moves off
//! `open` to `agreed` in one conditional update, so two presses start one
//! Session.

use api::Refusal;
use core_model::{LandsIn, LessonState};
use ipc::{Lesson, LessonSessionStarted, ManifestId, WireError};

use crate::session_agreeing::SESSION_NAMES_NO_REPOSITORY;
use crate::RetroBook;

/// An item that stands answered with no Session started for it, so there is
/// none to hand back. A 409.
const NOT_OPEN: &str = "fleet.lesson_not_open";

/// Which item: the Session, its retro's number and the item's place.
pub enum Item {
    Session(String, i64, u32),
}

/// An item as it stands, with what the rules read off it.
pub struct Held {
    pub state: LessonState,
    pub line: store::RetroLine,
    pub lesson: Lesson,
    /// Why the brief was not sent, as kept.
    pub send_failed: Option<String>,
}

impl RetroBook {
    pub async fn held_item(&self, lesson_id: &str, item: &Item) -> Result<Held, Refusal> {
        match item {
            Item::Session(session, retro, ordinal) => {
                let kept = self
                    .session_lesson_held(lesson_id, session, *retro, *ordinal)
                    .await?;
                let (state, line, send_failed) =
                    (kept.state, kept.line.clone(), kept.session_send_failed.clone());
                let lesson = self.session_lesson_standing(kept).await?;
                Ok(Held { state, line, lesson, send_failed })
            }
        }
    }

    /// The repository a `manifest` fix is worked in: the one its Session was
    /// worked in.
    pub async fn item_repository(&self, lesson_id: &str, item: &Item) -> Result<ManifestId, Refusal> {
        match item {
            Item::Session(session, _, _) => {
                let kept = self
                    .ctx
                    .store()
                    .lock()
                    .await
                    .session(session)
                    .map_err(|why| self.ctx.unwritten(why))?;
                kept.and_then(|kept| kept.manifest_id)
                    .filter(|id| !id.is_empty())
                    .map(ManifestId::carried)
                    .ok_or_else(|| {
                        Refusal::Unacceptable(WireError::raised(
                            SESSION_NAMES_NO_REPOSITORY,
                            format!(
                                "{lesson_id} is a fix in a repository, and its job was \
                                 started in none"
                            ),
                            self.ctx.run_id(),
                        ))
                    })
            }
        }
    }

    /// Move the item `open` to `agreed`, and say whether this call did.
    pub async fn claim_lesson_item(&self, item: &Item) -> Result<bool, Refusal> {
        let at = self.ctx.now();
        let mut store = self.ctx.store().lock().await;
        match item {
            Item::Session(_, retro, ordinal) => {
                store.agree_session_lesson(*retro, *ordinal, &at)
            }
        }
        .map_err(|why| self.ctx.unwritten(why))
    }

    pub async fn reopen_lesson_item(&self, item: &Item) {
        let mut store = self.ctx.store().lock().await;
        let _ = match item {
            Item::Session(_, retro, ordinal) => store.reopen_session_lesson(*retro, *ordinal),
        };
    }

    pub async fn keep_lesson_item_send_failed(&self, item: &Item, why: &str) -> Result<(), Refusal> {
        let mut store = self.ctx.store().lock().await;
        match item {
            Item::Session(_, retro, ordinal) => {
                store.keep_session_lesson_send_failed(*retro, *ordinal, why)
            }
        }
        .map_err(|why| self.ctx.unwritten(why))
    }

    pub async fn keep_lesson_item_session(&self, item: &Item, started: &str) -> Result<(), Refusal> {
        let mut store = self.ctx.store().lock().await;
        match item {
            Item::Session(_, retro, ordinal) => {
                store.keep_session_lesson_session(*retro, *ordinal, started)
            }
        }
        .map_err(|why| self.ctx.unwritten(why))
    }

    pub async fn keep_lesson_item_issue(&self, item: &Item, issue: &str) -> Result<(), Refusal> {
        let mut store = self.ctx.store().lock().await;
        match item {
            Item::Session(_, retro, ordinal) => store.keep_session_lesson_issue(*retro, *ordinal, issue),
        }
        .map_err(|why| self.ctx.unwritten(why))
    }

    /// Move the item `open` to `accepted`, with the Logbook entry its line was kept as.
    pub async fn accept_lesson_item(&self, item: &Item, entry: Option<&str>) -> Result<bool, Refusal> {
        let at = self.ctx.now();
        let mut store = self.ctx.store().lock().await;
        match item {
            Item::Session(_, retro, ordinal) => store.accept_session_lesson(*retro, *ordinal, entry, &at),
        }
        .map_err(|why| self.ctx.unwritten(why))
    }

    /// An item already answered, for File and Keep: `answered` is the one whose answer this press asks for.
    pub fn standing_answer(&self, held: Held, answered: bool) -> Result<Lesson, Refusal> {
        if answered {
            return Ok(held.lesson);
        }
        Err(Refusal::IllegalMove(WireError::raised(
            NOT_OPEN,
            format!("{} is {}, so it was answered another way", held.lesson.id, held.state.as_wire()),
            self.ctx.run_id(),
        )))
    }

    /// An item already answered. **Where a Session was started for it, that is
    /// the answer, and nothing starts**; any other answer has no Session to
    /// hand back.
    pub async fn standing_session(&self, held: Held) -> Result<LessonSessionStarted, Refusal> {
        let Some(session_id) = held.lesson.session_proposed.clone() else {
            return Err(Refusal::IllegalMove(WireError::raised(
                NOT_OPEN,
                format!(
                    "{} is {}, and no Job was started for it",
                    held.lesson.id,
                    held.state.as_wire()
                ),
                self.ctx.run_id(),
            )));
        };
        // **Never resent**: what was kept is read back, and nothing is sent.
        Ok(LessonSessionStarted {
            brief: brief_of(&held.line, &source_of(&held.lesson)),
            send_failed: held.send_failed,
            session_id,
            lesson: held.lesson,
        })
    }
}

/// Which Session the item came from, as the brief names it.
pub fn source_of(lesson: &Lesson) -> String {
    format!("Job {}", lesson.handle)
}

/// The first message an agent is sent for an item: the same parts
/// `request_of` hands the proposer, as words to the one who will do the work.
/// **Sent as it stands**, so it is short and plain.
pub fn brief_of(line: &store::RetroLine, source: &str) -> String {
    let title = line.title.as_deref().unwrap_or(&line.said);
    let what = line.what.as_deref().unwrap_or(&line.said);
    let mut brief = format!("{title}\n\nThis came up in a retro. {what}");
    if let Some(fix) = &line.fix {
        brief.push_str(&format!("\n\nPlease change this: {fix}"));
    }
    if line.lands_in == Some(LandsIn::Kit) {
        brief.push_str("\n\nThe fix is in Kit, the tools an agent is given.");
    }
    brief.push_str(&format!("\n\nIt is from the retro of {source}."));
    brief
}

/// The first message for one Job given several items: each item's title, what happened, its fix and where it is
/// from, numbered in the order asked. **One item is [`brief_of`]'s message**, word for word.
pub fn brief_of_many(items: &[(&store::RetroLine, String)]) -> String {
    if let [(line, source)] = items {
        return brief_of(line, source);
    }
    let mut brief = String::from("These came up in a retro. Please resolve them together, in this one Job.");
    for (at, (line, source)) in items.iter().enumerate() {
        let title = line.title.as_deref().unwrap_or(&line.said);
        let what = line.what.as_deref().unwrap_or(&line.said);
        brief.push_str(&format!("\n\n{}. {title}\n{what}", at + 1));
        if let Some(fix) = &line.fix {
            brief.push_str(&format!("\nPlease change this: {fix}"));
        }
        if line.lands_in == Some(LandsIn::Kit) {
            brief.push_str("\nThe fix is in Kit, the tools an agent is given.");
        }
        brief.push_str(&format!("\nIt is from the retro of {source}."));
    }
    brief
}

/// The title and the body of the issue filed for an item: the brief's own words.
pub fn issue_of(line: &store::RetroLine, source: &str) -> (String, String) {
    let title = line.title.clone().unwrap_or_else(|| line.said.clone());
    let mut body = line.what.clone().unwrap_or_else(|| line.said.clone());
    if let Some(fix) = &line.fix {
        body.push_str(&format!("\n\n{fix}"));
    }
    body.push_str(&format!("\n\nIt is from the retro of {source}."));
    (title, body)
}
