//! Whether a session's walk is open. `docs/concepts/session.md`, *Showing a window*.
//!
//! **Read off the thread, not off the waiting list.** The `walk:` item settles at the person's
//! first message after the window opened, and a note taken in the window is such a message, so
//! the walk would read as over at his first note.

use api::Refusal;
use ipc::{Instant, SessionRecord, SessionRow, SessionVoice, WithdrawWindow};

use crate::daemon::Fleet;

const WINDOW_WITHDRAW_UNNAMED: &str = "fleet.window_withdraw_unnamed";
const WINDOW_WITHDRAW_NOT_SHOWN: &str = "fleet.window_withdraw_not_shown";

/// What Bridge's Approve sends the session, ahead of the address. **Of several takes it names the
/// one approved between**: `Approved B, Needs you first: <address>`.
const APPROVED: &str = "Approved";

/// What the native walk bar's Ship it sends, in the same two shapes: the look is approved and the
/// change is to land without a preview.
const SHIPPED: &str = "Shipped";

/// Which button on the walk bar he pressed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pressed {
    Approve,
    ShipIt,
}

/// What the Job is told beside his words where the press was on a native walk: what each means for
/// what it does next.
pub fn pressed_told(pressed: Pressed, address: &str) -> Option<&'static str> {
    if !address.starts_with(crate::native_walks::PREFIX) {
        return None;
    }
    Some(match pressed {
        Pressed::Approve => "He approved the look: wire it, then offer a preview.",
        Pressed::ShipIt => "He pressed Ship it: land the change without offering a preview.",
    })
}

/// The address a walk press answers and which button it was, or `None` where the text is anything
/// else. Exactly the two shapes Bridge sends, so a person's own sentence that begins with the word is
/// not one. Read off the first line, so his notes under an approval leave it one.
pub fn walk_pressed(text: &str) -> Option<(Pressed, &str)> {
    let line = text.trim().lines().next()?;
    [(APPROVED, Pressed::Approve), (SHIPPED, Pressed::ShipIt)].into_iter().find_map(|(word, pressed)| {
        let rest = line.strip_prefix(word)?;
        if let Some(address) = rest.strip_prefix(": ") {
            return Some((pressed, address.trim()));
        }
        let take = rest.strip_prefix(' ')?;
        let mut letters = take.chars();
        (letters.next()?.is_ascii_uppercase() && letters.as_str().starts_with(", ")).then_some(())?;
        take.rsplit_once(": ").map(|(_, address)| (pressed, address.trim()))
    })
}

/// The take a walk press names, as its letter and the name the bar gave it: `Approved B, Needs you first: <address>`
/// gives `('B', "Needs you first")`. `None` for a walk with no takes.
pub fn take_pressed(text: &str) -> Option<(char, &str)> {
    let line = text.trim().lines().next()?;
    let rest = [APPROVED, SHIPPED].into_iter().find_map(|word| line.strip_prefix(word))?;
    let take = rest.strip_prefix(' ')?;
    let mut letters = take.chars();
    let letter = letters.next().filter(char::is_ascii_uppercase)?;
    let named = letters.as_str().strip_prefix(", ")?;
    named.rsplit_once(": ").map(|(name, _)| (letter, name))
}

/// What the walk card's Ask for changes sends, ahead of the address, a colon and his note: the
/// card's own `ASKED` (`crates/bridge-native/src/job_view/walk_card.rs`), which must match it.
const CHANGES_ASKED: &str = "Changes asked on the walk ";

/// The walk an Ask for changes from its card names, or `None` where the text is anything else.
pub fn changes_asked_address(text: &str) -> Option<&str> {
    let (url, _) = text.strip_prefix(CHANGES_ASKED)?.split_once(":\n")?;
    (!url.is_empty() && !url.contains(char::is_whitespace)).then_some(url)
}

/// What the walk card's Skip sends, ahead of the address: the card's own `SKIPPED`
/// (`crates/bridge-native/src/job_view/walk_card.rs`), which must match it.
const SKIPPED: &str = "Skipped: ";

/// The walk his Skip names, or `None` where the text is anything else. The whole message is the line.
pub fn skipped_address(text: &str) -> Option<&str> {
    let url = text.trim().strip_prefix(SKIPPED)?.trim();
    (!url.is_empty() && !url.contains(char::is_whitespace)).then_some(url)
}

/// What the Job reads beside his Skip on a walk.
pub fn skipped_told(url: &str) -> String {
    format!("He skipped the walk {url} without walking it: it approves nothing and is off his list. Do not show it again unless he asks for it; carry on with the rest of the work.")
}

/// What the Job reads beside his notes on a native walk: **the walk is held** until it shows it again.
pub fn held_told(url: &str) -> String {
    format!(
        "Fleet holds {url} at the build he walked: it does not rebuild or ask him again as you commit. Call show_window on it again once every note is in, and it builds from your commit then and reaches him whole."
    )
}

/// Whether the walk on `walk` is held for his notes: its newest row's build carries them. Held, it is
/// off his Needs you until the Job shows it again, which writes a row with none.
pub fn walk_held(rows: &[SessionRow], walk: &str) -> bool {
    rows.iter()
        .rev()
        .find_map(|row| match row {
            SessionRow::Window { url, variations, build, .. } if url == walk || variations.iter().any(|take| take.url == walk) => Some(build),
            _ => None,
        })
        .and_then(Option::as_ref)
        .is_some_and(|build| build.noted.is_some())
}

/// The address an Approve or a Ship it answers: either closes the walk.
pub fn approved_address(text: &str) -> Option<&str> {
    walk_pressed(text).map(|(_, address)| address)
}

/// The windows the Job showed that still stand: one artifact per page.
pub fn walk_windows(attachments: &[ipc::Attachment]) -> impl Iterator<Item = &ipc::Attachment> {
    attachments.iter().filter(|one| {
        one.kind == "artifact"
            && one.detail.get("form").map(String::as_str) == Some("window")
            && one.state == ipc::AttachmentState::Standing
    })
}

/// Whether the Job is changing the page now (`readiness.rs`).
pub fn is_working(window: &ipc::Attachment) -> bool {
    window.detail.get(super::readiness::WORKING).map(String::as_str) == Some("true")
}

/// Whether the page was changed after it was shown and has not been shown again. **Ready does not
/// clear it**; only showing the page again does (`readiness.rs`).
pub fn is_changed(window: &ipc::Attachment) -> bool {
    window.detail.get(super::readiness::CHANGED).map(String::as_str) == Some("true")
}

/// When the newest window row showing `walk` went out, or `None` for a page never shown.
pub fn walk_shown_at<'a>(rows: &'a [SessionRow], walk: &str) -> Option<&'a Instant> {
    rows.iter().rev().find_map(|row| match row {
        SessionRow::Window { at, url, variations, .. } if url == walk || variations.iter().any(|take| take.url == walk) => Some(at),
        _ => None,
    })
}

/// When the person approved the walk on `walk`, or `None` while he has not. **Only an Approve at or
/// after the newest window row showing it counts**, so a page shown again must be approved again. A
/// take's Approve is the window's, as it is for the walk item. A page never shown is not approved.
pub fn walk_approval<'a>(rows: &'a [SessionRow], walk: &str) -> Option<&'a Instant> {
    let (shown, url, takes) = rows.iter().rev().find_map(|row| match row {
        SessionRow::Window { at, url, variations, .. }
            if url == walk || variations.iter().any(|take| take.url == walk) =>
        {
            Some((at, url, variations))
        }
        _ => None,
    })?;
    rows.iter()
        .filter_map(|row| match row {
            SessionRow::Message { at, from: SessionVoice::You, text, .. } if at >= shown => {
                let address = approved_address(text)?;
                (address == walk || address == url || takes.iter().any(|take| take.url == address)).then_some(at)
            }
            _ => None,
        })
        .max()
}

/// One page wherever it is served: the address without its port or a trailing slash. A dev server
/// started again often takes another port, and what it serves there is the same walk.
fn page_of(address: &str) -> String {
    let (scheme, rest) = address.split_once("://").unwrap_or(("", address));
    let (authority, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = match authority.rsplit_once(':') {
        Some((host, port)) if !port.is_empty() && port.bytes().all(|one| one.is_ascii_digit()) => host,
        _ => authority,
    };
    format!("{scheme}://{host}{path}").trim_end_matches('/').to_string()
}

/// Whether a newer window replaced the one on `walk`: a later `window` row on another address shows
/// one of its pages, page or take, compared by [`page_of`]. **Only the same page replaces**: a newer
/// window of another page leaves this one waiting until his Approve.
pub fn replaced(rows: &[SessionRow], walk: &str) -> bool {
    let pages = |url: &str, takes: &[ipc::WindowTake]| -> Vec<String> {
        std::iter::once(url).chain(takes.iter().map(|take| take.url.as_str())).map(page_of).collect()
    };
    let Some(at) = rows.iter().rposition(|row| matches!(row, SessionRow::Window { url, .. } if url == walk)) else {
        return false;
    };
    let SessionRow::Window { url, variations, .. } = &rows[at] else {
        return false;
    };
    let mine = pages(url, variations);
    rows[at + 1..].iter().any(|row| {
        matches!(row, SessionRow::Window { url, variations, .. }
            if url != walk && pages(url, variations).iter().any(|page| mine.contains(page)))
    })
}

/// Whether the window on `walk` reaches him: **a native walk still building reaches him at once, marked
/// Building** (his ruling, 28 Nov 2026), and **one that did not build asks nothing**: the Job is told.
/// A page, and a walk shown before walks were built from a Job's commit, carry no build.
pub fn build_reaches_him(rows: &[SessionRow], walk: &str) -> bool {
    let build = rows.iter().rev().find_map(|row| match row {
        SessionRow::Window { url, variations, build, .. } if url == walk || variations.iter().any(|take| take.url == walk) => Some(build),
        _ => None,
    });
    build.and_then(Option::as_ref).is_none_or(|build| build.state != ipc::WalkBuildState::Failed)
}

/// The window on `walk`, page or take: the address it was shown on, from its newest row.
pub fn window_of<'a>(rows: &'a [SessionRow], walk: &str) -> Option<&'a str> {
    rows.iter().rev().find_map(|row| match row {
        SessionRow::Window { url, variations, .. } if url == walk || variations.iter().any(|take| take.url == walk) => {
            Some(url.as_str())
        }
        _ => None,
    })
}

/// Whether what Bridge said of a window is that nothing answered on its address: Chromium's own
/// error (`ERR_CONNECTION_REFUSED`) or a code it gave no name, as `capture/failed.ts` words a failed
/// load. A page that answered broken (`HTTP 500`, the error overlay) is still to be walked once fixed.
pub fn could_not_load(why: &str) -> bool {
    let why = why.trim();
    why.starts_with("ERR_") || why.starts_with("load failed")
}

/// The address of the walk open on this thread: the newest `window` row, unless it has ended.
pub fn open_walk(rows: &[SessionRow]) -> Option<&str> {
    rows.iter().rev().find_map(|row| match row {
        SessionRow::Window { url, ended_at, .. } => Some(ended_at.is_none().then_some(url.as_str())),
        _ => None,
    })?
}

impl Fleet {
    /// The address of the session's open walk. **A thread that will not read is no walk.**
    pub async fn walk_open(&self, session: &str) -> Option<String> {
        let rows = self.rows_of(session).await.ok()?;
        open_walk(&rows).map(str::to_string)
    }

    /// End the newest walk on `url` that is still open, whether `url` is its page or one of its
    /// takes: its row gets `ended_at` and is published again. Where none is open, nothing happens.
    pub async fn walk_ended(&self, session: &str, url: &str) {
        // A native walk's app is the walk's: it goes when the walk does.
        self.native_walks().stopped_for_walk(session, url);
        let Ok(rows) = self.rows_of(session).await else {
            return;
        };
        let open = rows.into_iter().rev().find_map(|row| match row {
            SessionRow::Window { id, at, title, url: shown, variations, steps, origins, brief, group, build, ended_at: None }
                if shown == url || variations.iter().any(|take| take.url == url) =>
            {
                Some(SessionRow::Window { id, at, title, url: shown, variations, steps, origins, brief, group, build, ended_at: Some(self.instant()) })
            }
            _ => None,
        });
        if let Some(ended) = open {
            self.row_put(session, ended).await;
            self.live_wait_walk_ended(session).await;
        }
    }

    /// His Skip on the walk's card: the walk ends with no answer and leaves his list, as a withdrawn one
    /// does, until the Job shows it again.
    pub async fn walk_skipped(&self, session: &str, url: &str) {
        // The ended row takes it off his list as well; the dismissal keeps it off until it is shown again.
        let _ = self.store().lock().await.dismiss_waiting(session, &format!("walk:{url}"));
        self.walk_ended(session, url).await;
    }

    /// `withdraw_window`: the walk on `url` gets the dismissal the person's own Dismiss writes, so it
    /// leaves his list and holds no plan, and its walk ends, so the job's questions are not refused
    /// for it. Showing the page again lifts the dismissal (`show_window`). **Only a window this job
    /// showed**, placed by the connection as `show_window` places it.
    pub async fn window_withdrawn(
        &self,
        caller: Option<api::Caller>,
        withdraw: WithdrawWindow,
    ) -> Result<SessionRecord, Refusal> {
        let url = withdraw.url.trim().to_string();
        let id = caller
            .and_then(|caller| self.session_holding(&caller))
            .or_else(|| withdraw.session_id.map(|named| named.as_str().trim().to_string()))
            .filter(|id| !id.is_empty())
            .ok_or_else(|| self.hosted_refusal(WINDOW_WITHDRAW_UNNAMED, "a job to withdraw it for"))?;
        {
            let mut store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(WINDOW_WITHDRAW_UNNAMED, "a job Fleet knows"))?;
            let showed = self.ledger_row(&store, &session)?.attachments.iter().any(|one| {
                one.kind == "artifact"
                    && one.detail.get("form").map(String::as_str) == Some("window")
                    && one.target == url
            });
            if !showed {
                return Err(self.hosted_refusal(
                    WINDOW_WITHDRAW_NOT_SHOWN,
                    &format!("this job showed no window on {url}. Name the address you passed to show_window"),
                ));
            }
            store.dismiss_waiting(&id, &format!("walk:{url}")).map_err(|why| self.ledger_fault(why))?;
        }
        self.walk_ended(&id, &url).await;
        let record = {
            let store = self.store().lock().await;
            let session = store
                .session(&id)
                .map_err(|why| self.ledger_fault(why))?
                .ok_or_else(|| self.hosted_refusal(WINDOW_WITHDRAW_UNNAMED, "a job Fleet knows"))?;
            self.ledger_row(&store, &session)?
        };
        self.publish(ipc::Event::SessionChanged(record.clone()));
        Ok(record)
    }
}
