//! The retro's *What it worked with* part: served off the newest retro, and the updates he ticks handed to the Job as
//! one message of his. `docs/concepts/retro.md`, *What it worked with*.

use std::sync::Arc;

use api::{HostedSessions, Refusal};
use ipc::{HandWorked, SendSessionMessage, SessionId, WireError, WorkedEntry, WorkedMark, WorkedOffer, WorkedWith};

use fleet_retro::worked::{entry_of, served};
use crate::daemon::Fleet;

/// A hand that names no suggestion.
const NONE_NAMED: &str = "fleet.retro_suggestions_none";
/// A hand naming an id the newest retro holds no suggestion under.
const UNKNOWN: &str = "fleet.retro_suggestion_unknown";

impl Fleet {
    /// `get_retro_worked_with`. **Empty until a retro is written**, never a 404 for a Job Fleet knows.
    pub async fn read_worked_with(&self, session_id: &str) -> Result<WorkedWith, Refusal> {
        let (_, worked) = self.worked_of(session_id).await?;
        Ok(worked)
    }

    /// `hand_retro_worked_with`: one message of his to the Job naming each update, then each kept handed. **Nothing is
    /// kept handed where the send is refused.**
    pub async fn hand_worked_with(self: &Arc<Self>, session_id: &str, hand: HandWorked) -> Result<WorkedWith, Refusal> {
        let unacceptable = |code: &str, message: String| Refusal::Unacceptable(WireError::raised(code, message, self.run_id()));
        if hand.suggestion_ids.is_empty() {
            return Err(unacceptable(NONE_NAMED, "no update was named to hand to the job".to_string()));
        }
        let (retro, WorkedWith { entries, .. }) = self.worked_of(session_id).await?;
        let unknown = |id: &str| unacceptable(UNKNOWN, format!("job {session_id}'s retro suggests no update named {id}"));
        let Some(retro) = retro else { return Err(unknown(&hand.suggestion_ids[0])) };
        let mut handing: Vec<&WorkedEntry> = Vec::new();
        for id in &hand.suggestion_ids {
            let named = entry_of(retro, id).and_then(|entry| entries.iter().find(|one| one.id == entry));
            let Some(named) = named else { return Err(unknown(id)) };
            if !handing.iter().any(|one| one.id == named.id) {
                handing.push(named);
            }
        }
        Arc::clone(self)
            .send_session_message(SendSessionMessage {
                session_id: SessionId::carried(session_id),
                text: message(&handing),
                attachments: Vec::new(),
                mentions: Vec::new(),
                sketches: Vec::new(),
            })
            .await?;
        let handed: Vec<String> = handing.iter().map(|one| one.id.clone()).collect();
        let at = self.now();
        self.store()
            .lock()
            .await
            .hand_session_retro_worked(retro, &handed, at.as_str())
            .map_err(|why| self.ledger_fault(why))?;
        self.read_worked_with(session_id).await
    }

    /// The newest retro's number and its part; `None` and nothing where no retro is written.
    async fn worked_of(&self, session_id: &str) -> Result<(Option<i64>, WorkedWith), Refusal> {
        let (_, last) = self.session_and_last_retro(session_id).await?;
        let Some(last) = last else { return Ok((None, WorkedWith { entries: Vec::new(), nothing_to_add: Vec::new() })) };
        let store = self.store().lock().await;
        let kept = store.session_retro_worked(last.retro_id).map_err(|why| self.ledger_fault(why))?;
        let nothing_to_add = store.session_retro_worked_none(last.retro_id).map_err(|why| self.ledger_fault(why))?;
        Ok((Some(last.retro_id), WorkedWith { entries: served(&store, last.retro_id, kept), nothing_to_add }))
    }
}

/// What the Job is told: one line an update, naming where it goes, and under it each line it takes out.
fn message(handing: &[&WorkedEntry]) -> String {
    let mut lines = vec!["Make these updates from this Job's retro:".to_string()];
    for entry in handing {
        let one = &entry.suggestion;
        let place = match (one.kind, one.section.as_deref()) {
            (WorkedOffer::Section, Some(section)) => format!("The {section} section of feature `{}`", one.place),
            (WorkedOffer::Section, None) => format!("The page of feature `{}`", one.place),
            (WorkedOffer::Pattern, _) => format!("The house patterns in `{}`", one.place),
            (WorkedOffer::Doc, _) => format!("`{}`", one.place),
        };
        lines.push(format!("- {place}: {}", one.words).trim_end().to_string());
        for gone in one.lines.iter().filter(|line| line.mark == WorkedMark::Removed) {
            lines.push(format!("  - Take out: {}", gone.text));
        }
    }
    lines.join("\n")
}
