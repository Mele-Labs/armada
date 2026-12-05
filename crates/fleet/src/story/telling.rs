//! A Job's story: its asks, open ones first, with what he was shown and decided, what was built and what was handed on.
//! `docs/concepts/job-story.md`, *A Job's story*.
//!
//! **An artifact goes to the ask he last spoke on before it was first kept.** Fleet records no message an artifact answers,
//! so the time is the one fact there is; what came before any of his asks stands in `shown_otherwise`.

use api::Refusal;
use ipc::{ArtifactForm, Ask, AskState, Instant, JobArtifact, JobStory, SessionId, SessionRow, SessionVoice, StoryAsk, StoryBuilt, StoryHanded, StoryReply, StoryShown};

use crate::daemon::Fleet;

/// What the story is built from, an ask at a time.
pub struct Entry {
    pub ask: Ask,
    pub built: Vec<StoryBuilt>,
    pub handed: Vec<StoryHanded>,
}

fn open(state: AskState) -> bool {
    !matches!(state, AskState::Built | AskState::Dropped)
}

fn shown_of(artifact: &JobArtifact) -> StoryShown {
    StoryShown {
        artifact: artifact.id.clone(),
        title: artifact.title.clone(),
        form: artifact.form,
        state: artifact.state,
        words: artifact.words.clone(),
        votes: artifact.votes.clone(),
        presses: artifact.presses.clone(),
        shown_at: artifact.revisions.first().map(|one| one.at.clone()).unwrap_or_else(|| Instant::carried("")),
        revision: None,
    }
}

/// The entries an artifact makes: one, and **one a revision for his doc**, the first when he started it and each
/// later one a Share, each under the ask he last spoke on before it.
fn shown_each(artifact: &JobArtifact) -> Vec<StoryShown> {
    match artifact.form {
        ArtifactForm::Doc => artifact
            .revisions
            .iter()
            .map(|one| StoryShown { shown_at: one.at.clone(), revision: Some(one.number), ..shown_of(artifact) })
            .collect(),
        _ => vec![shown_of(artifact)],
    }
}

/// Where an ask stands, in the plain words a line of the done card carries.
fn standing(entry: &Entry) -> String {
    match entry.ask.state {
        AskState::Backlog => String::from("backlog"),
        AskState::Building => String::from("being built"),
        AskState::Built => match entry.built.last() {
            Some(merge) => format!("built, pull request {}", merge.pull_request),
            None => String::from("built"),
        },
        AskState::Handed => match entry.handed.last() {
            Some(hand) => format!("handed to {}", hand.to_title.clone().unwrap_or_else(|| hand.to.as_str().to_string())),
            None => String::from("handed"),
        },
        AskState::Dropped => String::from("dropped"),
    }
}

/// The longest a reply of the Job's is kept.
const REPLY_CHARS: usize = 600;

/// `text` whole where it is short, else cut at the last word within [`REPLY_CHARS`] with an ellipsis.
fn reply_words(text: &str) -> String {
    let text = text.trim();
    let Some((end, _)) = text.char_indices().nth(REPLY_CHARS) else { return text.to_string() };
    let head = &text[..end];
    let head = match text[end..].starts_with(char::is_whitespace) {
        true => head,
        false => head.rfind(char::is_whitespace).map_or(head, |space| &head[..space]),
    };
    format!("{}...", head.trim_end())
}

/// A turn that is only a wrapper tag the harness or Fleet wrote, such as `<system-reminder>...</system-reminder>`.
fn wrapper_only(text: &str) -> bool {
    text.starts_with('<') && text.ends_with('>')
}

/// The Job's written replies under each ask, in `entries`' order. An ask owns the agent text rows after its first row
/// and before the nearest later first row of another ask said in the same thread. One whose first row is not in `rows` has none.
fn replies_of(session: &SessionId, entries: &[Entry], rows: &[SessionRow]) -> Vec<Vec<StoryReply>> {
    let starts: Vec<Option<usize>> =
        entries.iter().map(|entry| (&entry.ask.said_in == session).then(|| rows.iter().position(|row| row.id() == entry.ask.first_row)).flatten()).collect();
    starts
        .iter()
        .map(|start| {
            let Some(from) = *start else { return Vec::new() };
            let to = starts.iter().flatten().copied().filter(|other| *other > from).min().unwrap_or(rows.len());
            rows[from + 1..to]
                .iter()
                .filter_map(|row| match row {
                    SessionRow::Message { at, from: SessionVoice::Agent, text, notice: None, .. } => {
                        let text = text.trim();
                        (!text.is_empty() && !wrapper_only(text)).then(|| StoryReply { words: reply_words(text), at: at.clone() })
                    }
                    _ => None,
                })
                .collect()
        })
        .collect()
}

/// The story of `session`: the asks it holds, grouped, with each artifact under the ask he last spoke on and the Job's
/// replies under the ask they came after. Pure.
pub fn story_of(session: &SessionId, mut entries: Vec<Entry>, artifacts: &[JobArtifact], rows: &[SessionRow]) -> JobStory {
    entries.sort_by(|a, b| (!open(a.ask.state), a.ask.opened_at.as_str(), &a.ask.ask_id).cmp(&(!open(b.ask.state), b.ask.opened_at.as_str(), &b.ask.ask_id)));
    // When he spoke on each ask in this Job: its first words and each revision or answer written here.
    let spoke: Vec<Vec<&str>> = entries
        .iter()
        .map(|entry| {
            let first = (&entry.ask.said_in == session).then(|| entry.ask.opened_at.as_str());
            let later = entry.ask.said.iter().filter(|one| &one.session_id == session).map(|one| one.at.as_str());
            first.into_iter().chain(later).collect()
        })
        .collect();
    let mut shown: Vec<Vec<StoryShown>> = entries.iter().map(|_| Vec::new()).collect();
    let mut otherwise = Vec::new();
    let mut each: Vec<StoryShown> = artifacts.iter().flat_map(shown_each).collect();
    each.sort_by(|a, b| a.shown_at.as_str().cmp(b.shown_at.as_str()));
    for one in each {
        let owner = spoke
            .iter()
            .enumerate()
            .filter_map(|(at, times)| times.iter().copied().filter(|time| *time <= one.shown_at.as_str()).max().map(|time| (time, at)))
            .max_by(|a, b| a.0.cmp(b.0).then(b.1.cmp(&a.1)))
            .map(|(_, at)| at);
        match owner {
            Some(at) => shown[at].push(one),
            None => otherwise.push(one),
        }
    }
    let replies = replies_of(session, &entries, rows);
    let lead = entries.iter().map(|entry| format!("{}: {}", entry.ask.title, standing(entry))).collect();
    let asks = entries
        .into_iter()
        .zip(shown.into_iter().zip(replies))
        .map(|(entry, (shown, replies))| StoryAsk { open: open(entry.ask.state), ask: entry.ask, shown, built: entry.built, handed: entry.handed, replies })
        .collect();
    JobStory { session_id: session.clone(), asks, shown_otherwise: otherwise, lead, features: Vec::new() }
}

impl Fleet {
    /// `get_job_story`.
    pub async fn job_story_read(&self, session: &SessionId) -> Result<JobStory, Refusal> {
        let asks = self.job_asks_listed(session).await?.asks;
        let artifacts = self.job_artifacts(session.as_str()).await?;
        let rows = self.rows_of(session.as_str()).await?;
        let mut entries = Vec::new();
        let features;
        {
            let store = self.store().lock().await;
            features = self.feature_library().features_of_job_in(&store, session.as_str(), &asks, &self.projects_held()).map_err(|why| self.ledger_fault(why))?;
            for ask in asks {
                let built = store
                    .merges_of_ask(&ask.ask_id)
                    .map_err(|why| self.ledger_fault(why))?
                    .into_iter()
                    .map(|one| StoryBuilt { pull_request: one.pull_request, merged_at: Instant::carried(one.merged_at) })
                    .collect();
                let mut handed = Vec::new();
                for hand in store.handoffs_of_ask(&ask.ask_id).map_err(|why| self.ledger_fault(why))? {
                    let to_title = store.session(&hand.to_session).ok().flatten().and_then(|one| one.title);
                    handed.push(StoryHanded {
                        from: SessionId::carried(hand.from_session),
                        to: SessionId::carried(hand.to_session),
                        to_title,
                        at: Instant::carried(hand.at),
                    });
                }
                entries.push(Entry { ask, built, handed });
            }
        }
        Ok(JobStory { features, ..story_of(session, entries, &artifacts, &rows) })
    }
}
