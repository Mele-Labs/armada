//! An ask said outside a Job: a note on a screen, or words a project's session files with `file_ask`. Each that asks for
//! something is filed under the features it belongs to. `docs/concepts/job-story.md`, *An ask from outside a Job*.
//!
//! **Fleet files the note that waited unsent itself** (`notes_filed`), kind from the sorter a Job's messages go through,
//! features from where the note was left.
//!
//! **The same ask rows, with no Job.** `session_id` and `said_in` are empty, the words are kept as a message of that empty
//! Job under the key `note:<id>` or the ask's own id, and the ask opens in the backlog since nothing builds it yet.

use std::sync::Arc;

use api::Refusal;
use ipc::annotations::NoteRead;
use ipc::{Ask, AskKind, FileAsk, MessageKind};
use store::{ask_state, message_kind, sorted_by, KeptAsk, KeptMessage};

use super::asks::ask_wire;
use super::sorting;
use crate::daemon::Fleet;

const WORDS_BLANK: &str = "fleet.ask_words_blank";
use crate::feature_library::PROJECT_UNKNOWN as PROJECT;

impl Fleet {
    /// `file_ask`. **Nothing is kept on a refusal**, and a note already filed answers the ask it made.
    pub async fn ask_filed(&self, caller: Option<api::Caller>, file: FileAsk) -> Result<Ask, Refusal> {
        self.operator_called(caller)?;
        self.ask_kept(file).await
    }

    /// The ask `file` makes, whoever files it: a project's session through `file_ask`, or Fleet for a note (`notes_filed`).
    /// One rule for both, so a note is one ask whichever filed it.
    pub async fn ask_kept(&self, file: FileAsk) -> Result<Ask, Refusal> {
        let project = file.project.trim().to_string();
        let words = file.words.trim().to_string();
        if words.is_empty() {
            return Err(self.hosted_refusal(WORDS_BLANK, "an ask needs his words, and these are blank"));
        }
        if !self.projects_held().running().any(|one| one.id().as_str() == project) {
            return Err(self.hosted_refusal(PROJECT, &format!("no project is named `{project}`")));
        }
        let key = file.note.as_deref().map(str::trim).filter(|note| !note.is_empty()).map(|note| format!("note:{note}"));
        let mut store = self.store().lock().await;
        if let Some(key) = &key {
            let filed = store.message_sorted("", key).map_err(|why| self.ledger_fault(why))?.and_then(|one| one.ask_id);
            if let Some(kept) = filed.map(|id| store.ask(&id)).transpose().map_err(|why| self.ledger_fault(why))?.flatten() {
                return ask_wire(&store, &kept).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.story_not_found(super::asks::NO_SUCH_ASK, format!("no ask is named {}", kept.ask_id)));
            }
        }
        let mut slugs: Vec<String> = Vec::new();
        for slug in file.features.iter().map(|slug| slug.trim()).filter(|slug| !slug.is_empty()) {
            let held = crate::feature_library::slug_held(&store, &project, slug).map_err(|why| self.ledger_fault(why))?;
            let held = held.ok_or_else(|| self.feature_unknown(slug))?;
            if !slugs.contains(&held) {
                slugs.push(held);
            }
        }
        let now = self.now().as_str().to_string();
        let ask_id = self.mint().ulid().as_str().to_lowercase();
        let title = file.title.as_deref().map(str::trim).filter(|title| !title.is_empty()).map(|title| sorting::cut(title, sorting::TITLE_CHARS)).unwrap_or_else(|| sorting::title_from(&words));
        let ask = KeptAsk {
            ask_id: ask_id.clone(),
            session_id: String::new(),
            manifest_id: None,
            project: Some(project),
            kind: sorting::ask_kind_word(file.kind).to_string(),
            title,
            state: ask_state::BACKLOG.to_string(),
            building: None,
            opened_at: now.clone(),
            state_at: now.clone(),
        };
        store.keep_ask(&ask).map_err(|why| self.ledger_fault(why))?;
        store.keep_ask_features(&ask_id, &slugs).map_err(|why| self.ledger_fault(why))?;
        store
            .keep_message(&KeptMessage {
                session_id: String::new(),
                row_id: key.unwrap_or_else(|| ask_id.clone()),
                kind: message_kind::NEW_ASK.to_string(),
                ask_id: Some(ask_id),
                words,
                at: now.clone(),
                sorted_by: sorted_by::FLEET.to_string(),
                sorted_at: now,
            })
            .map_err(|why| self.ledger_fault(why))?;
        ask_wire(&store, &ask).map_err(|why| self.ledger_fault(why))?.ok_or_else(|| self.story_not_found(super::asks::NO_SUCH_ASK, format!("no ask is named {}", ask.ask_id)))
    }

    /// Each note that waited out its ten minutes open and sent to no Job, filed as an ask. **The note's own id is the key**,
    /// so a note seen twice is one ask, as `file_ask` keeps it.
    pub async fn notes_filed(self: &Arc<Self>) {
        // A note waits unfiled while `features.jobStory` is off, and is filed once it is on.
        if !self.job_story_on() {
            return;
        }
        for (manifest, read) in self.notes_left().await {
            // A note on Armada waits on Armada's first mate where one runs, and is filed if it does nothing.
            if self.note_left_held_for_first_mate(&manifest, &read).await {
                continue;
            }
            if let Err(why) = self.note_filed(&manifest, &read).await {
                self.warned("a note left on a screen was not filed as an ask", format!("{}: {why:?}", read.id));
            }
        }
    }

    /// `read` filed under the features of where it was left, in the first project of `manifest` that holds any, else the first
    /// project holding it. **Talk and a question are no ask**, as in a Job; a sorter that failed leaves it a change request,
    /// since he left the note to be built.
    pub async fn note_filed(&self, manifest: &str, read: &NoteRead) -> Result<(), Refusal> {
        let words = read.text.trim();
        let projects: Vec<String> = self.projects_held().holding(&ipc::ManifestId::carried(manifest).to_domain()).into_iter().map(|one| one.id().as_str().to_string()).collect();
        if words.is_empty() || projects.is_empty() {
            return Ok(());
        }
        let files: Vec<String> = [read.source.as_ref(), read.definition.as_ref()].into_iter().flatten().map(|one| one.file.clone()).collect();
        let (project, features) = {
            let store = self.store().lock().await;
            let mut found = None;
            for project in projects.iter().filter(|project| store.project_has_features(project).unwrap_or(false)) {
                let slugs = crate::feature_library::features_of_note(&store, project, manifest, &files, read.component.as_deref()).unwrap_or_default();
                if !slugs.is_empty() {
                    found = Some((project.clone(), slugs));
                    break;
                }
            }
            found.unwrap_or_else(|| (projects[0].clone(), Vec::new()))
        };
        let corrections = self.store().lock().await.corrections(sorting::EXAMPLES).unwrap_or_default();
        let sorted = match self.story_asked(&sorting::question(words, &[], &[], &corrections)).await {
            Ok(reply) => sorting::read_of(&reply, words, &[]),
            Err(why) => {
                self.warned("a note left on a screen was not sorted", why);
                None
            }
        };
        let (kind, title) = match sorted {
            Some(one) if one.kind == MessageKind::NewAsk => (one.ask_kind.unwrap_or(AskKind::ChangeRequest), one.title),
            Some(_) => return Ok(()),
            None => (AskKind::ChangeRequest, None),
        };
        self.ask_kept(FileAsk { project, kind, words: words.to_string(), title, features, note: Some(read.id.clone()) }).await.map(|_| ())
    }
}
