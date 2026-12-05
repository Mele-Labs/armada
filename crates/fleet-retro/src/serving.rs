//! `list_lessons`, and how an item of a Session's retro is named and listed.

use api::Refusal;
use ipc::{LandsIn, Lesson, LessonState, Lessons, ManifestId, ReopenedLesson, RetroChange, RetroItem};
use store::KeptSessionLesson;

use crate::RetroBook;

/// What names one item of a Session's retro: the Session, its retro's number
/// and the item's place. A Session's id holds hyphens, so the number is
/// marked `r`, which [`parsed_session`] reads back.
pub fn session_lesson_id(session: &str, retro: i64, ordinal: usize) -> String {
    format!("{session}-r{retro}-{ordinal}")
}

/// The Session, retro and place an id names, or `None` where it names none.
pub fn parsed_session(id: &str) -> Option<(String, i64, u32)> {
    let (rest, ordinal) = id.rsplit_once('-')?;
    let (session, retro) = rest.rsplit_once('-')?;
    let retro = retro.strip_prefix('r')?.parse().ok()?;
    (!session.is_empty()).then_some((session.to_string(), retro, ordinal.parse().ok()?))
}

/// An item of a retro with where it stands.
pub fn item_of(lesson: KeptSessionLesson) -> RetroItem {
    let line = lesson.line;
    let change = line.change.as_ref().map(RetroChange::from);
    RetroItem {
        id: session_lesson_id(&lesson.session_id, lesson.retro_id, lesson.ordinal as usize),
        who: line.whose.into(),
        title: line.title,
        what: line.what,
        fix: line.fix,
        statement: line.said,
        evidence: line.evidence,
        lands_in: line.lands_in.map(LandsIn::from),
        state: Some(lesson.state.into()),
        session_proposed: lesson.session_proposed,
        applied: lesson.applied.then(|| change.clone()).flatten(),
        change,
        reader: line.reader.map(Into::into),
        reopened: lesson.reopened.map(|was| ReopenedLesson {
            lesson_id: session_lesson_id(&was.session_id, was.retro_id, was.ordinal as usize),
            session_proposed: was.session_proposed,
            issue_filed: was.issue_filed,
            logbook_entry: was.logbook_entry,
        }),
        issue_filed: lesson.issue_filed,
        logbook_entry: lesson.logbook_entry,
        // Fleet's to say, from the repository: `retro::lessons`.
        for_cleanup: false,
        cleanup_filing: None,
    }
}

/// One row of the Lessons listing for a Session's item. Its `handle` is the
/// Session's address.
pub fn session_lesson_of(
    lesson: KeptSessionLesson,
    session: ipc::RetroSession,
) -> Lesson {
    let handle = crate::session_writing::handle_of(&lesson.session_id);
    let at = (&lesson.at).into();
    let state = LessonState::from(lesson.state);
    let line = item_of(lesson);
    Lesson {
        id: line.id,
        handle,
        at,
        who: line.who,
        title: line.title,
        what: line.what,
        fix: line.fix,
        statement: line.statement,
        evidence: line.evidence,
        lands_in: line.lands_in,
        state,
        session_proposed: line.session_proposed,
        session,
        applied: line.applied,
        change: line.change,
        reader: line.reader,
        reopened: line.reopened,
        issue_filed: line.issue_filed,
        logbook_entry: line.logbook_entry,
    }
}

impl RetroBook {
    /// Every written retro's items, newest first, narrowed to one repository's
    /// Sessions where one is named, to where each fix lands where that is, and to
    /// one state. **A Manifest Fleet does not serve is refused**, as every
    /// narrowed list is.
    pub async fn list_lessons(
        &self,
        manifest_id: Option<ManifestId>,
        lands_in: Option<LandsIn>,
        state: Option<LessonState>,
        most: u32,
    ) -> Result<Lessons, Refusal> {
        let within = manifest_id;
        let mut lessons = Vec::new();
        let sessions = self
            .ctx
            .store()
            .lock()
            .await
            .session_lessons(
                most,
                lands_in.map(|lands| lands.domain()),
                Some(state.map_or(core_model::LessonState::Open, |state| state.domain())),
            )
            .map_err(|cause| self.ctx.unread(store::ReadError::Unreadable(cause)))?;
        for lesson in sessions {
            let kept = self
                .ctx
                .store()
                .lock()
                .await
                .session(&lesson.session_id)
                .ok()
                .flatten();
            let Some(kept) = kept else { continue };
            if let Some(within) = &within {
                if kept.manifest_id.as_deref() != Some(within.as_str()) {
                    continue;
                }
            }
            lessons.push(session_lesson_of(lesson, crate::session_writing::session_of(&kept)));
        }
        lessons.sort_by(|one, other| other.at.as_str().cmp(one.at.as_str()));
        lessons.truncate(most as usize);
        Ok(Lessons { lessons })
    }
}
