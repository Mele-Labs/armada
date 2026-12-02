//! A Session's retro, drawn in its thread while it is written. Since 23.78.
//! `docs/concepts/retro.md`, *A Session's retro*.
//!
//! **A progress report and no record.** The `retro` row says which stage the writing is in, how
//! much of the answer has arrived and the items as they settle. Every put is best effort, and
//! the model call is the same whether anything is listening, so losing every frame keeps the
//! same retro. A terminal Session has no rows of Fleet's, so [`Live::none`] reports nothing and
//! its call is the unwatched one.

use std::time::Duration;

use adapter_traits::CallProgress;
use ipc::{Instant, PartialRetroItem, RetroStage, SessionRow};
use tokio::time::Instant as Clock;

use crate::streamed::settled_items;

/// The least between two replacements of the row for a count or an item moving. **A stage
/// change and the final state are never held to it.**
pub const GAP: Duration = Duration::from_millis(250);

/// What a row left `writing` by a Fleet that has gone is shown as.
pub const RESTARTED: &str = "Fleet restarted while it was written";

/// The row being kept, and when it was last sent.
pub struct Progress {
    id: String,
    at: Instant,
    stage: RetroStage,
    stage_since: Instant,
    characters: u64,
    /// The answer so far, joined. The items are read off it when a row is sent and not before.
    written: String,
    retro: Option<i64>,
    why: Option<String>,
    moved: bool,
    sent_at: Option<Clock>,
}

impl Progress {
    pub fn begin(id: String, at: Instant, stage: RetroStage) -> Progress {
        Progress {
            id,
            stage_since: at.clone(),
            at,
            stage,
            characters: 0,
            written: String::new(),
            retro: None,
            why: None,
            moved: false,
            sent_at: None,
        }
    }

    /// The row as it stands. Items are drawn only while the model is writing.
    pub fn row(&self) -> SessionRow {
        let items: Vec<PartialRetroItem> = match self.stage {
            RetroStage::Writing => settled_items(&self.written),
            _ => Vec::new(),
        };
        SessionRow::Retro {
            id: self.id.clone(),
            at: self.at.clone(),
            stage: self.stage,
            stage_since: self.stage_since.clone(),
            characters: self.characters,
            items,
            retro: self.retro,
            why: self.why.clone(),
        }
    }

    /// Take one frame of the call. Cheap: nothing is read until a row is sent.
    pub fn heard(&mut self, progress: CallProgress) {
        if let CallProgress::Answering { characters, text } = progress {
            self.characters += characters;
            self.written.push_str(&text);
            self.moved = true;
        }
    }

    /// Whether a replacement for movement may go now.
    pub fn due(&self, now: Clock) -> bool {
        self.moved
            && self
                .sent_at
                .is_none_or(|sent| now.saturating_duration_since(sent) >= GAP)
    }

    /// When the movement held back may go, if any is.
    pub fn next_due(&self) -> Option<Clock> {
        self.moved
            .then(|| self.sent_at.map_or_else(Clock::now, |sent| sent + GAP))
    }

    /// The row, sent at `now`.
    pub fn sent(&mut self, now: Clock) -> SessionRow {
        self.moved = false;
        self.sent_at = Some(now);
        self.row()
    }

    /// Move to a stage. `None` where it is the stage it is in.
    pub fn staged(
        &mut self,
        stage: RetroStage,
        since: Instant,
        now: Clock,
    ) -> Option<SessionRow> {
        if self.stage == stage {
            return None;
        }
        self.stage = stage;
        self.stage_since = since;
        Some(self.sent(now))
    }

    pub fn written(&mut self, retro: i64, since: Instant, now: Clock) -> SessionRow {
        self.retro = Some(retro);
        self.stage = RetroStage::Written;
        self.stage_since = since;
        self.sent(now)
    }

    pub fn failed(&mut self, why: String, since: Instant, now: Clock) -> SessionRow {
        self.why = Some(why);
        self.stage = RetroStage::Failed;
        self.stage_since = since;
        self.sent(now)
    }
}

/// A retro's row in a hosted Session's thread, or nothing for a Session without one.
pub struct Live {
    pub session: String,
    pub progress: Option<Progress>,
}

impl Live {
    pub fn none() -> Live {
        Live {
            session: String::new(),
            progress: None,
        }
    }

    pub fn on(session: &str, progress: Progress) -> Live {
        Live {
            session: session.to_string(),
            progress: Some(progress),
        }
    }
}
