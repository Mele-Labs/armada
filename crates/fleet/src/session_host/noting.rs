//! `send_session_note`: a note the person pinned on a page, sent to a Session whole.
//!
//! **Fleet finds the lines first, then sends as `send_session_message` sends**: the thread keeps
//! the person's words, and where he pointed, the candidates and the page's state are lines Fleet
//! adds after them, as a mention's line is added ahead. `send_session_notes` sends a walk's notes
//! so in one turn, numbered.

use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use api::Refusal;
use ipc::{
    NoteCrop, NoteSent, NoteState, NotesSent, SendSessionMessage, SendSessionNote, SendSessionNotes, SessionNote,
    SessionUpload,
};

use super::annotating::NoteShown;
use crate::daemon::Fleet;
use crate::note_locating::{located, runs_of, Located, StampRead};

/// Notes sent with none among them. A 422.
const NOTES_EMPTY: &str = "fleet.session_notes_empty";
/// A file larger than this is not a page's source.
const LARGEST_READ: u64 = 1024 * 1024;

impl Fleet {
    pub async fn note_sent(self: Arc<Self>, sent: SendSessionNote) -> Result<NoteSent, Refusal> {
        self.note_sent_after(sent, None).await
    }

    /// [`Self::note_sent`], with `brief` ahead of his words in what the agent reads: a Mod Job's.
    /// The thread still keeps his words alone.
    pub(super) async fn note_sent_after(
        self: Arc<Self>,
        sent: SendSessionNote,
        brief: Option<&str>,
    ) -> Result<NoteSent, Refusal> {
        let SendSessionNote { session_id, note } = sent;
        let id = session_id.as_str().to_string();
        let terminal = self.terminal_session(&id).await?;
        let found = self.note_found(&id, &note).await;
        let text = note.said.trim().to_string();
        let mut lines = told(&note, &found, note.crop.is_some().then_some((1, 1)));
        lines.extend(background(&note));
        let ahead = brief.map(|brief| format!("{brief}\n\n")).unwrap_or_default();
        let held = self.walks_held_by(&id, vec![note.address.as_str()]).await;
        lines.extend(held.iter().map(|url| super::walking::held_told(url)));
        // A blank line after his words, so the lines Fleet adds read as about the note, not as more of it.
        let instead = format!("{ahead}{text}\n\n{}", lines.join("\n"));
        let sent = SendSessionMessage {
            session_id,
            text,
            attachments: note.crop.iter().map(|crop| picture(crop, "pinned-note.png")).collect(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        let session = Arc::clone(&self).send_known_added(terminal, sent, None, Some(instead)).await?;
        // A note taken in a window: the session will now change the page.
        if in_a_window(&note) {
            self.window_noted(&id).await;
        }
        for url in &held {
            self.walk_notes_reached(&id, url).await;
        }
        self.notes_kept(&id, NoteShown::pinned(&note).into_iter().collect()).await;
        Ok(NoteSent { session, candidates: found.candidates })
    }

    /// `send_session_notes`: one turn, each note numbered with its words and its own lines, and the
    /// handoff once. The thread keeps the words alone, numbered; a batch of one is a single note.
    pub async fn notes_sent(self: Arc<Self>, sent: SendSessionNotes) -> Result<NotesSent, Refusal> {
        let SendSessionNotes { session_id, mut notes } = sent;
        if notes.len() == 1 {
            let note = notes.remove(0);
            let one = self.note_sent(SendSessionNote { session_id, note }).await?;
            return Ok(NotesSent { session: one.session, candidates: vec![one.candidates] });
        }
        if notes.is_empty() {
            return Err(self.hosted_refusal(NOTES_EMPTY, "the notes sent hold no note: send at least one"));
        }
        let id = session_id.as_str().to_string();
        let terminal = self.terminal_session(&id).await?;
        let (mut said, mut blocks, mut candidates) = (Vec::new(), Vec::new(), Vec::new());
        // Only a note with a crop adds an attachment, so its picture is the next one after those before it.
        let mut pictures = 0;
        for (at, note) in notes.iter().enumerate() {
            let shot = note.crop.is_some().then(|| {
                pictures += 1;
                (at + 1, pictures)
            });
            let found = self.note_found(&id, note).await;
            let words = format!("{}. {}", at + 1, note.said.trim());
            let mut block = words.clone();
            for line in told(note, &found, shot).into_iter().chain(background(note)) {
                block.push_str("\n   ");
                block.push_str(&line);
            }
            said.push(words);
            blocks.push(block);
            candidates.push(found.candidates);
        }
        let addresses: Vec<&str> = notes.iter().map(|note| note.address.as_str()).collect();
        let held = self.walks_held_by(&id, addresses).await;
        let instead = blocks.into_iter().chain(held.iter().map(|url| super::walking::held_told(url))).collect::<Vec<_>>().join("\n\n");
        let sent = SendSessionMessage {
            session_id,
            text: said.join("\n"),
            attachments: notes
                .iter()
                .enumerate()
                .filter_map(|(at, note)| Some(picture(note.crop.as_ref()?, &format!("pinned-note-{}.png", at + 1))))
                .collect(),
            mentions: Vec::new(),
            sketches: Vec::new(),
        };
        let session = Arc::clone(&self).send_known_added(terminal, sent, None, Some(instead)).await?;
        if notes.iter().any(in_a_window) {
            self.window_noted(&id).await;
        }
        for url in &held {
            self.walk_notes_reached(&id, url).await;
        }
        self.notes_kept(&id, notes.iter().filter_map(NoteShown::pinned).collect()).await;
        Ok(NotesSent { session, candidates })
    }

    /// The native walks among `addresses` the Job has open with a build: his notes on them hold them.
    async fn walks_held_by(&self, session: &str, addresses: Vec<&str>) -> Vec<String> {
        let mut held: Vec<String> = Vec::new();
        for address in addresses {
            if !held.iter().any(|one| one == address) && self.walk_row_of(session, address).await.is_some() {
                held.push(address.to_string());
            }
        }
        held
    }

    /// The lines `note`'s screen was drawn from.
    async fn note_found(&self, session: &str, note: &SessionNote) -> Located {
        let checkout = self.note_checkout(session, &note.address).await;
        match &checkout {
            Some(checkout) => {
                let (checkout, place) = (checkout.clone(), note.place.clone());
                tokio::task::spawn_blocking(move || searched(&checkout, &place))
                    .await
                    .unwrap_or_else(|_| Located { candidates: Vec::new(), stamp: StampRead::Absent })
            }
            None => Located { candidates: Vec::new(), stamp: StampRead::Absent },
        }
    }

    /// The checkout that served `address`: the one a server Fleet holds answers on its port, else
    /// the Session's slot, else its repository's root.
    async fn note_checkout(&self, session: &str, address: &str) -> Option<PathBuf> {
        if let Some(port) = port_of(address) {
            let serving = self
                .servers()
                .every()
                .into_iter()
                .find(|one| one.phase != ipc::ServerPhase::Exited && one.ports.iter().any(|held| held.port == port));
            if let Some(server) = serving {
                return Some(PathBuf::from(server.checkout.path));
            }
        }
        let who = crate::clashing::Who::Session(session.to_string());
        if let Some(slot) = self.writing_in(&who).await.and_then(|standing| standing.worktrees.into_iter().next()) {
            return Some(slot);
        }
        let manifest = self.store().lock().await.session(session).ok().flatten()?.manifest_id?;
        self.repositories().serving(&manifest).map(|served| PathBuf::from(served.root()))
    }
}

/// A note taken in a window, whose page the Session will now change: a web page's, or a native walk's
/// (`armada://walk/<name>`). A note on Bridge itself (`armada://native/...`) is on no page the Job showed.
fn in_a_window(note: &SessionNote) -> bool {
    in_a_window_at(&note.address)
}

fn in_a_window_at(address: &str) -> bool {
    ["http://", "https://", "armada://walk/"].iter().any(|scheme| address.starts_with(scheme))
}

fn picture(crop: &NoteCrop, name: &str) -> SessionUpload {
    SessionUpload { name: name.to_string(), media_type: crop.media_type.clone(), data: crop.data.clone() }
}

/// The port `address` was loaded from, its scheme's own where it names none.
fn port_of(address: &str) -> Option<u16> {
    let (scheme, rest) = address.split_once("://")?;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    match host.rsplit_once(':') {
        Some((_, port)) if !port.ends_with(']') => port.parse().ok(),
        _ => match scheme {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        },
    }
}

/// The files of `checkout` holding the screen's words, and the stamp's own wherever it exists,
/// ranked. A search git would not answer finds nothing, and the note is still sent.
fn searched(checkout: &Path, place: &ipc::NotePlace) -> Located {
    let runs: Vec<String> = runs_of(place).into_iter().map(|run| run.words).collect();
    let mut paths = adapters::source_search::files_holding(checkout, &runs).unwrap_or_default();
    let stamped = place
        .stamp
        .as_deref()
        .and_then(|stamp| stamp.rsplit_once(':'))
        .map(|(path, _)| path.trim_start_matches("./").to_string())
        .filter(|path| Path::new(path).components().all(|part| matches!(part, Component::Normal(_))));
    if let Some(path) = stamped {
        if !paths.contains(&path) {
            paths.push(path);
        }
    }
    let files: Vec<(String, String)> = paths
        .into_iter()
        .filter_map(|path| {
            let at = checkout.join(&path);
            let size = std::fs::metadata(&at).ok().filter(|meta| meta.is_file())?.len();
            (size <= LARGEST_READ).then_some(())?;
            Some((path, std::fs::read_to_string(&at).ok()?))
        })
        .collect();
    located(place, &files)
}

/// Heads what Fleet adds to a note, so the agent reads his words as the request and these as where to look.
const WHERE_LEAD: &str = "Where he pointed, to find the code; not the request:";
/// The code matches told: the best few, so they do not outweigh his words.
const CANDIDATES_TOLD: usize = 3;
/// The components named around the spot, nearest first.
const CHAIN_TOLD: usize = 3;

/// The Job open when he pinned the note, said to be background so the turn starts from his words.
fn background(note: &SessionNote) -> Vec<String> {
    if note.job.is_empty() {
        return Vec::new();
    }
    let mut lines = vec!["Background, not the task: the Job he had open when he pinned this".to_string()];
    lines.extend(note.job.iter().cloned());
    lines
}

/// What the agent reads after the person's words, short of the handoff. `shot` is the note's number and
/// the place of its picture among the attachments, when it has one: the agent never sees the file names.
fn told(note: &SessionNote, found: &Located, shot: Option<(usize, usize)>) -> Vec<String> {
    let place = &note.place;
    let element = &place.element;
    let named = element.label.as_deref().filter(|label| !label.trim().is_empty()).unwrap_or(&element.text);
    let mut lines = vec![
        WHERE_LEAD.to_string(),
        format!(
            "Pointed at: {} \"{}\"{}",
            element.tag,
            named.trim(),
            note.note_id.as_deref().map(|id| format!(" (note {id})")).unwrap_or_default()
        ),
    ];
    if let Some((number, image)) = shot {
        lines.push(format!(
            "Screenshot: image {image} of this message, the whole window, ring {number} marks what he pointed at"
        ));
    }
    // No match says nothing the agent can use, so it is no line.
    if !found.candidates.is_empty() {
        lines.push("Candidates:".to_string());
        for (at, one) in found.candidates.iter().take(CANDIDATES_TOLD).enumerate() {
            lines.push(format!("{}. {}:{} — {}", at + 1, one.file, one.line, one.why));
            lines.push(format!("   {}", one.text));
        }
    }
    if let StampRead::Dropped(why) = &found.stamp {
        lines.push(format!("Stamp: {why}"));
    }
    if let Some(state) = state_line(&note.state) {
        lines.push(format!("State: {state}"));
    }
    lines.push(format!("Page: {}", note.address));
    let chain: Vec<&str> = place.component.iter().chain(place.owners.iter()).take(CHAIN_TOLD).map(String::as_str).collect();
    let mut inside = Vec::new();
    if !place.nearby.is_empty() {
        inside.push(place.nearby.join(" ← "));
    }
    if !chain.is_empty() {
        inside.push(format!("component chain {}", chain.join(" ← ")));
    }
    if !inside.is_empty() {
        lines.push(format!("Inside: {}", inside.join("; ")));
    }
    lines
}

fn state_line(state: &NoteState) -> Option<String> {
    let mut parts = Vec::new();
    // A tab says which page he was on; a pressed button's label is its words run together, and reads as noise.
    let tabs: Vec<&str> = state.selected.iter().map(String::as_str).filter(|one| one.starts_with("tab ")).collect();
    if !tabs.is_empty() {
        parts.push(format!("{} selected", tabs.join(", ")));
    }
    if let Some(walk) = &state.walk {
        parts.push(format!("walk {} step {} of {}", walk.name, walk.step, walk.of));
    }
    if let Some(take) = &state.take {
        parts.push(format!("take {}, {}", take.letter, take.name));
    }
    if let Some(scenario) = &state.scenario {
        parts.push(format!("scenario {scenario}"));
    }
    (!parts.is_empty()).then(|| parts.join("; "))
}

#[cfg(test)]
mod tests {
    use super::in_a_window_at;

    #[test]
    fn a_note_on_a_native_walk_is_taken_in_its_window_and_one_on_bridge_itself_is_not() {
        assert!(in_a_window_at("armada://walk/native-blocks-document"), "a native walk's page changes after his notes");
        assert!(in_a_window_at("http://localhost:5173/one"));
        assert!(!in_a_window_at("armada://native/Jobs"), "Bridge itself is no page the Job showed");
    }
}
