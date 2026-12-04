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

use adapter_traits::{CleanupQueue, NotTracked, QueuedIssue};
use api::Refusal;
use core_model::{LandsIn, LessonState};
use ipc::{FiledHow, Lesson, LessonSessionStarted, ManifestId, WireError};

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

/// What the brief of a Job given ticked items ends with: their repository keeps no cleanup queue, which is why a Job
/// has them, so it asks the owner first.
pub const NO_CLEANUP_QUEUE: &str = "This repository has no cleanup queue, so a Job was started on these retro items. \
Before you start, ask the owner whether to start one here, so a Cleanup Job works the items of later retros.";

/// The first message for one Job given several items: each item's title, what happened, its fix and where it is
/// from, numbered in the order asked, then [`NO_CLEANUP_QUEUE`]. **One item is [`brief_of`]'s message** with that line.
pub fn brief_of_many(items: &[(&store::RetroLine, String)]) -> String {
    let mut brief = listed(items);
    brief.push_str("\n\n");
    brief.push_str(NO_CLEANUP_QUEUE);
    brief
}

fn listed(items: &[(&store::RetroLine, String)]) -> String {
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

/// Words too common to say what an item is about.
const COMMON: [&str; 16] =
    ["that", "this", "with", "from", "were", "when", "then", "than", "have", "into", "only", "each", "does", "what", "before", "after"];

/// An item's key words: its words of four letters or more, lower case, less the common ones.
pub fn key_words(title: &str) -> Vec<String> {
    let mut words: Vec<String> = Vec::new();
    for word in title.split(|c: char| !c.is_alphanumeric()).map(str::to_lowercase) {
        if word.chars().count() >= 4 && !COMMON.contains(&word.as_str()) && !words.contains(&word) {
            words.push(word);
        }
    }
    words
}

/// The open issue an item titled `title` is added to rather than filed anew. `same` is what a search for the title
/// found and `near` what one for its longest key word found, best first.
// An open issue titled the same, in any case, first; else `near`'s top hit, and only where its title holds half the
// item's key words or more, and two at least.
pub fn matching<'a>(title: &str, same: &'a [QueuedIssue], near: &'a [QueuedIssue]) -> Option<&'a QueuedIssue> {
    let title = title.trim();
    if let Some(exact) = same.iter().find(|one| one.title.trim().eq_ignore_ascii_case(title)) {
        return Some(exact);
    }
    let keys = key_words(title);
    let top = near.first()?;
    let theirs = key_words(&top.title);
    let shared = keys.iter().filter(|key| theirs.contains(key)).count();
    (shared >= 2 && shared * 2 >= keys.len()).then_some(top)
}

/// The longest of an item's key words, the one a search for a near issue is made with.
pub fn search_word(title: &str) -> Option<String> {
    key_words(title).into_iter().fold(None, |best: Option<String>, word| match &best {
        Some(held) if held.chars().count() >= word.chars().count() => best,
        _ => Some(word),
    })
}

/// The priority an item is filed at in the cleanup queue, 0 the highest.
const CLEANUP_PRIORITY: u8 = 2;

/// Put an item titled `title` with `body` in the cleanup queue at `root`: added to the open issue [`matching`] finds,
/// as a comment, or filed as a new bug. The issue, and which. Blocking: `bd` runs.
pub fn put_in_queue(queue: &dyn CleanupQueue, root: &str, title: &str, body: &str) -> Result<(String, FiledHow), NotTracked> {
    let same = queue.open_matching(root, title)?;
    let exact = matching(title, &same, &[]).is_some();
    let near = match (exact, search_word(title)) {
        (false, Some(word)) => queue.open_matching(root, &word)?,
        _ => Vec::new(),
    };
    match matching(title, &same, &near) {
        Some(found) => {
            queue.comment(root, &found.reference, &format!("This came up again in a retro.\n\n{title}\n\n{body}"))?;
            Ok((found.reference.clone(), FiledHow::Added))
        }
        None => Ok((queue.file_bug(root, title, body, CLEANUP_PRIORITY)?, FiledHow::Filed)),
    }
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

#[cfg(test)]
mod tests {
    use adapter_traits::QueuedIssue;

    use super::{matching, search_word};

    fn issue(reference: &str, title: &str) -> QueuedIssue {
        QueuedIssue { reference: reference.to_string(), title: title.to_string() }
    }

    #[test]
    fn an_item_matches_an_open_issue_titled_the_same_first() {
        let same = [issue("a-1", "A stranded write names no slot for the Job"), issue("a-2", "a stranded write names no slot")];
        assert_eq!(matching("A stranded write names no slot", &same, &[]).map(|one| one.reference.as_str()), Some("a-2"));
    }

    #[test]
    fn the_top_near_hit_matches_only_where_it_shares_half_the_key_words_and_two_at_least() {
        let title = "A stranded write names no slot";
        assert_eq!(search_word(title).as_deref(), Some("stranded"));
        let near = [issue("a-3", "Stranded Jobs are listed twice"), issue("a-4", "A stranded write names no slot")];
        assert_eq!(matching(title, &[], &near), None, "the top hit shares one key word of four");
        let near = [issue("a-5", "The stranded write names nothing"), issue("a-6", "x")];
        assert_eq!(matching(title, &[], &near).map(|one| one.reference.as_str()), Some("a-5"), "stranded, write and names");
        assert_eq!(matching("Stranded", &[], &[issue("a-7", "Stranded")]), None, "one key word is never two");
    }
}
