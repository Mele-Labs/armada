//! His notes on a pull request's lines, in its panel's Files tab (`shared-panel/job-notes-lines.tsx` and
//! `job-notes.ts`). Fleet keeps them on this Mac and posts nothing to the forge. A note is started from a
//! line's gutter, saved with ⌘↩ or Save note, and stands under its line. The notes bar sends the unsent
//! ones to a Job as one message, then Fleet records them as sent, so the Job can resolve each by its id.

use std::rc::Rc;

use chrono::Utc;
use gpui::{div, prelude::*, px, AnyElement, Context, Entity, Role, SharedString, Subscription, Window};
use gpui_component::input::{Enter, InputEvent, Textarea, TextareaState};
use ipc::{NoteSide, NoteStatus, PullRequestNote, PullRequestNotes, SavePullRequestNote, SendPullRequestNotes};

use super::pr_panel::{icon_button, small_button, PullPanel};
use super::pulls::Pull;
use super::rows::{glyph, mono, tip, Size};
use super::JobView;
use crate::diff::{Drawn, Gutter, Slots};
use crate::dropdown::Entry;
use crate::labels::labelled;
use crate::look::{token, Look};

const LABEL: &str = "Note for the job";

/// The box a note is written in, under the line it is about. `editing` names the note it changes. A
/// panel holds one box for a new note, which a press on another line moves (`composing`), and one box
/// for each note being changed (`NoteCard`'s own `editing`), all open at once.
pub(super) struct NoteBox {
    pub path: String,
    pub index: usize,
    pub line: u32,
    pub side: NoteSide,
    pub editing: Option<String>,
    pub input: Entity<TextareaState>,
    /// The words are kept under this while they are being written (`keep`); it also names the box.
    pub keep: String,
    _typing: Subscription,
}

/// What the Job reads: each note numbered, with the file and line the forge names it by and the id to
/// resolve it with (`messageOf`).
fn message_of(number: u64, notes: &[&PullRequestNote]) -> String {
    let mut lines = vec![
        format!("Notes on #{number} from the owner, kept on his Mac and not posted to the pull request. When you have dealt with a note, call resolve_pull_request_note with its id."),
        String::new(),
    ];
    for (at, note) in notes.iter().enumerate() {
        let removed = if note.side == NoteSide::Left { " on the removed line" } else { "" };
        lines.push(format!("{}. {}:{}{removed} [{}]: {}", at + 1, note.path, note.line, note.id, note.body));
    }
    lines.join("\n")
}

fn unsent(note: &PullRequestNote) -> bool {
    note.sent_to.is_none()
}

/// Where a note is: its file and line, or the pull request where it names no file.
fn note_place(note: &PullRequestNote) -> String {
    if note.path.is_empty() {
        "Pull request".to_string()
    } else {
        format!("{}:{}", note.path, note.line)
    }
}

/// The Job a note went to, by its title then.
fn sent_to(note: &PullRequestNote) -> String {
    note.sent_title.clone().unwrap_or_else(|| "the job".into())
}

/// What has become of a note: its glyph and what it says.
fn note_state(note: &PullRequestNote) -> (&'static str, String) {
    if note.status == NoteStatus::Done {
        ("check", format!("Resolved by {}", sent_to(note)))
    } else if note.sent_to.is_some() {
        ("check", format!("Sent to {}", sent_to(note)))
    } else {
        ("notebook", "Kept on this Mac, not sent yet".into())
    }
}

impl JobView {
    fn pull_notes<'a>(&'a self, panel: &PullPanel) -> &'a [PullRequestNote] {
        panel.patches_key().and_then(|key| self.panes.notes.get(&key)).map_or(&[], Vec::as_slice)
    }

    /// `GET /pull_request_notes/:manifest/:number`, on opening and on every entry to Files. On mock data
    /// the scenario's notes, once, so what he writes stays.
    pub(super) fn want_pull_notes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(key), Some(manifest), number) = (panel.patches_key(), panel.pull.manifest.clone(), panel.pull.number) else { return };
        if self.fleet.is_none() {
            if !self.panes.notes.contains_key(&key) {
                self.panes.notes.insert(key, crate::data_source::get().pull_notes(&format!("{manifest}#{number}")).unwrap_or_default());
            }
            return;
        }
        self.get(
            format!("/pull_request_notes/{}/{number}", super::wire::encoded(&manifest)),
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Ok(read) = answer.and_then(|bytes| ipc::decode::<PullRequestNotes>("PullRequestNotes", &bytes).map_err(|why| why.to_string())) {
                    this.panes.notes.insert(key, read.notes);
                    cx.notify();
                }
            }),
        );
    }

    /// A line's gutter was pressed, or Edit on a note: the box opens under the line with the words kept for it.
    fn open_note_box(&mut self, path: String, index: usize, place: (u32, NoteSide), editing: Option<(String, String)>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(key) = panel.patches_key() else { return };
        let keep = match &editing {
            Some((id, _)) => format!("job-notes:edit:{id}"),
            None => format!("job-notes:{key}:{path}:{index}"),
        };
        if let Some(open) = self.pull_panel().and_then(|panel| panel.note_boxes.iter().find(|open| open.keep == keep)) {
            open.input.update(cx, |input, cx| input.focus(window, cx));
            return;
        }
        let kept = self.draft_words(&keep);
        let words = if kept.is_empty() { editing.as_ref().map(|(_, body)| body.clone()).unwrap_or_default() } else { kept };
        let input = cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8));
        input.update(cx, |input, cx| {
            input.set_value(words, window, cx);
            input.focus(window, cx);
        });
        let kept_key = keep.clone();
        let typing = cx.subscribe_in(&input, window, move |this, input, event: &InputEvent, _, cx| {
            if let InputEvent::Change = event {
                let text = input.read(cx).value().to_string();
                this.keep_words(&kept_key, &text, cx);
                cx.notify();
            }
        });
        if let Some(panel) = self.pull_panel_mut() {
            if editing.is_none() {
                panel.note_boxes.retain(|open| open.editing.is_some());
            }
            panel.note_boxes.push(NoteBox { path, index, line: place.0, side: place.1, editing: editing.map(|(id, _)| id), input, keep, _typing: typing });
        }
        cx.notify();
    }

    /// Cancel puts the box away and leaves its words kept (`LineComposer`). The keys go back to the panel, which the box had.
    fn cancel_note(&mut self, keep: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(panel) = self.pull_panel_mut() {
            panel.note_boxes.retain(|open| open.keep != keep);
        }
        self.focus_pull_panel(window, cx);
        cx.notify();
    }

    /// Discard puts the box away and forgets its words, so it opens empty the next time.
    fn discard_words(&mut self, keep: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_words(keep, "", cx);
        self.cancel_note(keep, window, cx);
    }

    /// Save note, or ⌘↩ in its box: a new note is made on its line, or the note being changed takes the words
    /// (`POST /pull_request_notes/:manifest/:number`). A blank box saves nothing.
    fn save_note(&mut self, keep: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(open) = panel.note_boxes.iter().find(|open| open.keep == keep) else { return };
        let body = open.input.read(cx).value().trim().to_string();
        if body.is_empty() {
            return;
        }
        let (Some(key), Some(manifest), number) = (panel.patches_key(), panel.pull.manifest.clone(), panel.pull.number) else { return };
        let (path, line, side, editing, keep) = (open.path.clone(), open.line, open.side, open.editing.clone(), open.keep.clone());
        self.keep_words(&keep, "", cx);
        if let Some(panel) = self.pull_panel_mut() {
            panel.note_boxes.retain(|open| open.keep != keep);
        }
        // The box held the keys; they go back to the panel, or the window has none to hand an act to.
        self.focus_pull_panel(window, cx);
        if self.fleet.is_none() {
            let notes = self.panes.notes.entry(key).or_default();
            match editing {
                Some(id) => {
                    if let Some(note) = notes.iter_mut().find(|note| note.id == id) {
                        note.body = body;
                    }
                }
                None => {
                    let id = format!("note-{}", notes.len() + 1);
                    let repository = manifest.clone();
                    notes.push(PullRequestNote { id, repository, number: u32::try_from(number).unwrap_or_default(), path, line, side, body, status: NoteStatus::Open, sent_to: None, sent_title: None, sent_at: None, created_at: Utc::now().to_rfc3339() });
                }
            }
            cx.notify();
            return;
        }
        let save = match editing {
            Some(id) => SavePullRequestNote { id: Some(id), path: None, line: None, side: None, body },
            None => SavePullRequestNote { id: None, path: Some(path), line: Some(line), side: Some(side), body },
        };
        self.post(
            format!("/pull_request_notes/{}/{number}", super::wire::encoded(&manifest)),
            ipc::encode(&save),
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Ok(note) = answer.and_then(|bytes| ipc::decode::<PullRequestNote>("PullRequestNote", &bytes).map_err(|why| why.to_string())) {
                    let notes = this.panes.notes.entry(key).or_default();
                    match notes.iter_mut().find(|one| one.id == note.id) {
                        Some(one) => *one = note,
                        None => notes.push(note),
                    }
                    cx.notify();
                }
            }),
        );
    }

    /// Remove the note (`POST /pull_request_notes/:manifest/:number/:id/remove`); Fleet answers the notes left.
    fn remove_note(&mut self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(key), Some(manifest), number) = (panel.patches_key(), panel.pull.manifest.clone(), panel.pull.number) else { return };
        if self.fleet.is_none() {
            self.panes.notes.entry(key).or_default().retain(|note| note.id != id);
            self.shut_empty_notes_list();
            cx.notify();
            return;
        }
        self.post_bare(
            format!("/pull_request_notes/{}/{number}/{}/remove", super::wire::encoded(&manifest), super::wire::encoded(&id)),
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Ok(read) = answer.and_then(|bytes| ipc::decode::<PullRequestNotes>("PullRequestNotes", &bytes).map_err(|why| why.to_string())) {
                    this.panes.notes.insert(key, read.notes);
                    this.shut_empty_notes_list();
                    cx.notify();
                }
            }),
        );
    }

    /// Send to job: the unsent notes go to the Job as one message, as its own box sends one, and once it took
    /// them Fleet records them as sent to it (`sendNotes`, `recordSent`).
    fn send_notes(&mut self, to: String, title: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(key), Some(manifest), number) = (panel.patches_key(), panel.pull.manifest.clone(), panel.pull.number) else { return };
        let unsent: Vec<&PullRequestNote> = self.pull_notes(panel).iter().filter(|note| unsent(note)).collect();
        if unsent.is_empty() {
            return;
        }
        let ids: Vec<String> = unsent.iter().map(|note| note.id.clone()).collect();
        let text = message_of(number, &unsent);
        let target = to.clone();
        self.send_to_job(to, text, format!("ledger:pr:{number}"), window, cx, move |this, window, cx| {
            if this.fleet.is_none() {
                let at = Utc::now().to_rfc3339();
                for note in this.panes.notes.entry(key).or_default().iter_mut().filter(|note| ids.contains(&note.id)) {
                    note.sent_to = Some(ipc::SessionId::carried(target.clone()));
                    note.sent_title = Some(title.clone());
                    note.sent_at = Some(at.clone());
                }
                cx.notify();
                return;
            }
            this.record_sent(key, manifest, number, ids, target, title, window, cx);
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn record_sent(&mut self, key: String, manifest: String, number: u64, note_ids: Vec<String>, to: String, title: String, window: &mut Window, cx: &mut Context<Self>) {
        let body = ipc::encode(&SendPullRequestNotes { note_ids, session_id: ipc::SessionId::carried(to), title });
        self.post(
            format!("/pull_request_notes/{}/{number}/sent", super::wire::encoded(&manifest)),
            body,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Ok(read) = answer.and_then(|bytes| ipc::decode::<PullRequestNotes>("PullRequestNotes", &bytes).map_err(|why| why.to_string())) {
                    this.panes.notes.insert(key, read.notes);
                    cx.notify();
                }
            }),
        );
    }

    /// What one file's lines carry in Files: the gutter that starts a note, and under a line its notes and
    /// the open box (`useLineNotes`). None where the pull request has no repository to keep notes under.
    pub(super) fn note_slots(&self, panel: &PullPanel, path: &str, drawn: &Rc<Drawn>, places: &Rc<Vec<Option<(u64, bool)>>>, look: &Look, cx: &Context<Self>) -> Slots {
        if panel.pull.manifest.is_none() {
            return Slots::default();
        }
        let view = cx.entity().downgrade();
        let at_path = path.to_string();
        let press_places = places.clone();
        let press: Rc<dyn Fn(usize, bool, &mut Window, &mut gpui::App)> = Rc::new(move |index, _, window, cx| {
            let Some(Some((line, left))) = press_places.get(index).copied() else { return };
            let side = if left { NoteSide::Left } else { NoteSide::Right };
            let path = at_path.clone();
            let _ = view.update(cx, |this, cx| this.open_note_box(path, index, (line as u32, side), None, window, cx));
        });
        let named = drawn.clone();
        let name: Rc<dyn Fn(usize) -> String> = Rc::new(move |index| {
            let text = named.files.first().and_then(|file| file.lines.get(index)).map(|line| line.text.trim());
            format!("{LABEL} on {}", text.unwrap_or("this line"))
        });
        let mut slots = Slots { gutter: Some(Gutter { label: LABEL.into(), name: Some(name), press }), ..Slots::default() };
        let notes = self.pull_notes(panel);
        for (index, place) in places.iter().enumerate() {
            let Some((line, left)) = *place else { continue };
            let side = if left { NoteSide::Left } else { NoteSide::Right };
            let here: Vec<&PullRequestNote> = notes
                .iter()
                .filter(|note| note.path == path && u64::from(note.line) == line && note.side == side && (panel.notes_resolved || note.status == NoteStatus::Open))
                .collect();
            let writing = panel.note_boxes.iter().find(|open| open.editing.is_none() && open.path == path && open.index == index);
            if here.is_empty() && writing.is_none() {
                continue;
            }
            if writing.is_some() {
                slots.picked = Some(index);
            }
            let mut under: Vec<AnyElement> = Vec::new();
            for note in here {
                match panel.note_boxes.iter().find(|open| open.editing.as_deref() == Some(note.id.as_str())) {
                    Some(open) => under.push(self.note_box_view(open, look, cx)),
                    None => under.push(self.note_card(note, look, cx)),
                }
            }
            if let Some(open) = writing {
                under.push(self.note_box_view(open, look, cx));
            }
            slots.under.insert(index, div().flex().flex_col().gap(look.length(token::SPACE_2)).children(under).into_any_element());
        }
        slots
    }

    /// Discard on a saved note, on its card: Fleet forgets it. One already
    /// sent leaves only his list, since the Job it went to keeps the message, and the tooltip says so.
    fn discard_note(&self, note: &PullRequestNote, place: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let to = sent_to(note);
        let said = match (note.sent_to.is_some(), note.status) {
            (_, NoteStatus::Done) => format!("Removes the note from this Mac. {to} resolved it"),
            (true, NoteStatus::Open) => format!("Removes the note from this Mac. {to} has it already"),
            (false, NoteStatus::Open) => "Removes the note from this Mac".to_string(),
        };
        let id = note.id.clone();
        labelled(
            small_button(look, SharedString::from(format!("note-discard:{place}:{}", note.id)), "Discard", false, true)
                .tooltip(tip(said))
                .on_click(cx.listener(move |this, _, window, cx| this.remove_note(id.clone(), window, cx))),
            Role::Button,
            format!("Discard the note on {}:{}", note.path, note.line),
        )
        .into_any_element()
    }

    /// What has become of a note, as a glyph that names it on hover.
    fn note_mark(note: &PullRequestNote, place: &str, look: &Look) -> AnyElement {
        let (icon, said) = note_state(note);
        labelled(
            div().id(SharedString::from(format!("note-mark:{place}:{}", note.id))).flex_none().tooltip(tip(said.clone())).child(glyph(look, icon, Size::Small, look.color(token::FG_MUTED))),
            Role::Image,
            said,
        )
        .into_any_element()
    }

    /// His notes Files draws under no line: a push took their line out of the diff, or their file. Read
    /// against the pull request's own patches; nothing until they are read.
    fn notes_off_the_diff<'a>(&'a self, panel: &PullPanel) -> Vec<&'a PullRequestNote> {
        let Some(key) = panel.patches_key() else { return Vec::new() };
        let Some(Ok(patches)) = self.panes.patches.get(&key) else { return Vec::new() };
        self.pull_notes(panel)
            .iter()
            .filter(|note| panel.notes_resolved || note.status == NoteStatus::Open)
            .filter(|note| {
                let (_, places) = self.parsed_file(&key, &note.path, patches.files.iter().find(|one| one.path == note.path));
                let place = Some((u64::from(note.line), note.side == NoteSide::Left));
                !places.iter().any(|one| *one == place)
            })
            .collect()
    }

    /// Every note the list shows, in the order the keys walk it: the unsent ones whose line is drawn, then the
    /// notes off the diff, each with whether it is off. A note stands in one section only.
    fn notes_rows<'a>(&'a self, panel: &PullPanel) -> Vec<(&'a PullRequestNote, bool)> {
        let off = self.notes_off_the_diff(panel);
        let mut rows: Vec<(&PullRequestNote, bool)> = self.pull_notes(panel).iter().filter(|note| unsent(note) && !off.iter().any(|one| one.id == note.id)).map(|note| (note, false)).collect();
        rows.extend(off.into_iter().map(|note| (note, true)));
        rows
    }

    /// The list of his notes on this pull request, open under the notes bar: a section for the unsent ones and
    /// one for those off the diff. A row says where its note is and its first line; a press goes to it, and the
    /// bin beside it removes that note at once.
    fn pull_notes_list(&self, panel: &PullPanel, rows: &[(&PullRequestNote, bool)], look: &Look, cx: &Context<Self>) -> AnyElement {
        let at = panel.notes_at.min(rows.len().saturating_sub(1));
        let head = |id: &'static str, said: &'static str| {
            labelled(
                div().id(id).px(look.length(token::SPACE_1)).pt(look.length(token::SPACE_1)).text_color(look.color(token::FG_SUBTLE)).font_weight(gpui::FontWeight(look.number(token::WEIGHT_MEDIUM))).child(said),
                Role::Heading,
                said,
            )
            .into_any_element()
        };
        let mut children: Vec<AnyElement> = Vec::new();
        for (index, (note, off)) in rows.iter().enumerate() {
            if index == 0 && !*off {
                children.push(head("notes-unsent-head", "Not sent yet"));
            }
            if *off && (index == 0 || !rows[index - 1].1) {
                children.push(head("notes-off-head", "Off the diff"));
            }
            let place = note_place(note);
            let first = note.body.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default().to_string();
            let (go, drop) = (note.id.clone(), note.id.clone());
            let remove = labelled(
                icon_button(look, SharedString::from(format!("note-remove:{}", note.id)), "trash-2", "Remove note".into()).on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.remove_note(drop.clone(), window, cx);
                })),
                Role::Button,
                format!("Remove the note on {place}"),
            );
            let words = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .child(div().truncate().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(first.clone())))
                .child(div().truncate().font_family(mono(look)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(place.clone())));
            children.push(
                labelled(
                    div()
                        .id(SharedString::from(format!("note-row:{}", note.id)))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .min_w_0()
                        .px(look.length(token::SPACE_1))
                        .py(look.length(token::SPACE_1))
                        .rounded(look.length(token::RADIUS_MD))
                        .cursor_pointer()
                        .when(index == at, |row| row.bg(look.color(token::BG_HOVER)))
                        .hover(|style| style.bg(look.color(token::BG_HOVER)))
                        .tooltip(tip(if *off { "Open the file" } else { "Go to the line" }))
                        .on_click(cx.listener(move |this, _, window, cx| this.go_to_note(&go, window, cx)))
                        .child(div().flex_none().w(look.length(token::SPACE_4)).flex().justify_center().child(Self::note_mark(note, "list", look)))
                        .child(words)
                        .child(remove),
                    Role::ListItem,
                    format!("{place} {first}"),
                )
                .into_any_element(),
            );
        }
        labelled(
            div()
                .id("notes-list")
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .max_h(look.length(token::SPACE_12) * 4.)
                .overflow_y_scroll()
                .track_scroll(&panel.notes_scroll)
                .children(children),
            Role::List,
            "Notes on this pull request",
        )
        .into_any_element()
    }

    /// The count was pressed, or N: the list of notes opens under the bar, or goes. The keys come to the panel,
    /// so the arrows move through the rows.
    pub(super) fn toggle_notes_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut() else { return };
        panel.notes_open = !panel.notes_open;
        panel.notes_at = 0;
        let opened = panel.notes_open;
        if opened {
            self.focus_pull_panel(window, cx);
        }
        cx.notify();
    }

    /// A row of the list pressed: Files comes forward with the note's line marked and scrolled to. A note off
    /// the diff has no line, so its file is scrolled to; one on no file opens Overview.
    fn go_to_note(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(note) = self.pull_notes(panel).iter().find(|note| note.id == id).cloned() else { return };
        if note.path.is_empty() {
            self.pull_tab(super::pr_panel::PullTab::Overview, window, cx);
            return;
        }
        // Coming to Files from another tab resets its scroll; already there, the body is left where it stands.
        if self.pull_panel().is_some_and(|panel| panel.tab != super::pr_panel::PullTab::Files) {
            self.pull_tab(super::pr_panel::PullTab::Files, window, cx);
        }
        let off = self.pull_panel().is_some_and(|panel| self.notes_off_the_diff(panel).iter().any(|one| one.id == note.id));
        let at = self.pull_panel().and_then(|panel| panel.files_page()).and_then(|page| page.files.iter().position(|file| file.path == note.path));
        if let Some(panel) = self.pull_panel_mut() {
            panel.shut.remove(&note.path);
            panel.current = Some(note.path.clone());
            panel.land = (!off).then(|| super::pr_files::Landing { path: note.path.clone(), start: u64::from(note.line), end: u64::from(note.line), old: note.side == NoteSide::Left, due: Rc::new(std::cell::Cell::new(true)) });
        }
        if off {
            if let Some(at) = at {
                self.pull_file_pressed(at, note.path.clone(), cx);
            }
        }
        self.want_pull_patches(window, cx);
        self.focus_pull_panel(window, cx);
        cx.notify();
    }

    /// The keys of the list of notes, while it is open and the panel itself holds the keys: ↑ and ↓ move, ↩
    /// goes to the note, ⌫ and ⌦ remove it, Esc closes the list. N opens it where the bar is drawn.
    pub(super) fn notes_key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if event.keystroke.modifiers.modified() {
            return false;
        }
        let key = event.keystroke.key.as_str();
        let Some((focus, panel)) = self.pull_panel_focus() else { return false };
        let rows: Vec<String> = self.notes_rows(panel).iter().map(|(note, _)| note.id.clone()).collect();
        if !panel.notes_open {
            if key == "n" && focus.is_focused(window) && !rows.is_empty() {
                self.toggle_notes_list(window, cx);
                return true;
            }
            return false;
        }
        if key == "escape" {
            if let Some(panel) = self.pull_panel_mut() {
                panel.notes_open = false;
            }
            cx.notify();
            return true;
        }
        if !focus.is_focused(window) || rows.is_empty() {
            return false;
        }
        let at = panel.notes_at.min(rows.len() - 1);
        match key {
            "down" | "up" => {
                let next = if key == "down" { (at + 1).min(rows.len() - 1) } else { at.saturating_sub(1) };
                let first_off = self.notes_rows(panel).iter().position(|(_, off)| *off);
                // The section heads are children of the list too, one over the first row of each section.
                let heads = if first_off.is_some_and(|first| next >= first) { 1 + usize::from(first_off != Some(0)) } else { 1 };
                if let Some(panel) = self.pull_panel_mut() {
                    panel.notes_at = next;
                    panel.notes_scroll.scroll_to_item(next + heads);
                }
                crate::ui_sounds::moved();
            }
            "enter" => self.go_to_note(&rows[at], window, cx),
            "backspace" | "delete" => self.remove_note(rows[at].clone(), window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// His notes are gone: the list that held them shuts, so the next note he writes does not open it.
    fn shut_empty_notes_list(&mut self) {
        let empty = self.pull_panel().is_some_and(|panel| self.notes_rows(panel).is_empty());
        if let Some(panel) = self.pull_panel_mut().filter(|_| empty) {
            panel.notes_open = false;
        }
    }

    /// One note under its line (`NoteCard`): a dashed card in his own hue, what has become of it, its words,
    /// Edit until it is sent and Discard.
    fn note_card(&self, note: &PullRequestNote, look: &Look, cx: &Context<Self>) -> AnyElement {
        let to = sent_to(note);
        let done = note.status == NoteStatus::Done;
        let who = if done { format!("Resolved by {to}") } else { LABEL.to_string() };
        let mark = Self::note_mark(note, "line", look);
        let edit = unsent(note).then(|| {
            let (id, body) = (note.id.clone(), note.body.clone());
            let (path, line, side) = (note.path.clone(), note.line, note.side);
            labelled(
                icon_button(look, SharedString::from(format!("note-edit:{}", note.id)), "pencil", "Edit the note".into()).on_click(cx.listener(move |this, _, window, cx| {
                    this.open_note_box(path.clone(), usize::MAX, (line, side), Some((id.clone(), body.clone())), window, cx);
                })),
                Role::Button,
                "Edit the note",
            )
        });
        let remove = self.discard_note(note, "line", look, cx);
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .pl(look.length(token::SPACE_3))
            .pr(look.length(token::SPACE_2))
            .py(look.length(token::SPACE_1))
            .text_color(look.color(token::FG_MUTED))
            .child(mark)
            .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_DEFAULT)).font_weight(gpui::FontWeight(look.number(token::WEIGHT_MEDIUM))).child(who))
            .children(edit)
            .child(remove);
        labelled(
            div()
                .id(SharedString::from(format!("note:{}", note.id)))
                .flex()
                .flex_col()
                .min_w_0()
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_dashed()
                .border_color(look.color(token::YOU_EDGE))
                .bg(look.color(token::BG_RAISED))
                .child(div().relative().child(div().absolute().inset_0().rounded(look.length(token::RADIUS_MD)).bg(look.color(token::YOU).opacity(0.08))).child(head))
                .child(div().px(look.length(token::SPACE_3)).pb(look.length(token::SPACE_2)).child(self.pull_prose(format!("note-body:{}", note.id), &note.body, look, cx))),
            Role::Article,
            LABEL,
        )
        .into_any_element()
    }

    /// The box under a line (`LineComposer`): three lines to write in, Cancel and Save note. ⌘↩ saves; Enter
    /// starts a new line.
    fn note_box_view(&self, open: &NoteBox, look: &Look, cx: &Context<Self>) -> AnyElement {
        let blank = open.input.read(cx).value().trim().is_empty();
        let field = div()
            .id(SharedString::from(format!("note-box-field:{}", open.keep)))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_SUNKEN))
            .child(Textarea::new(&open.input).appearance(false));
        let (cancel_key, save_key, sent_key, discard_key) = (open.keep.clone(), open.keep.clone(), open.keep.clone(), open.keep.clone());
        let discard = labelled(
            small_button(look, SharedString::from(format!("note-box-discard:{}", open.keep)), "Discard", false, true)
                .tooltip(tip("Closes the box and forgets its words"))
                .on_click(cx.listener(move |this, _, window, cx| this.discard_words(&discard_key, window, cx))),
            Role::Button,
            "Discard",
        );
        let cancel = labelled(
            small_button(look, SharedString::from(format!("note-box-cancel:{}", open.keep)), "Cancel", false, true).on_click(cx.listener(move |this, _, window, cx| this.cancel_note(&cancel_key, window, cx))),
            Role::Button,
            "Cancel",
        );
        let save = small_button(look, SharedString::from(format!("note-box-save:{}", open.keep)), "Save note", false, !blank)
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .text_color(look.color(token::FG_DEFAULT))
            .tooltip(tip("Save note \u{b7} \u{2318}\u{21a9}"))
            .when(!blank, |button| button.on_click(cx.listener(move |this, _, window, cx| this.save_note(&save_key, window, cx))));
        labelled(
            div()
                .id(SharedString::from(format!("note-box:{}", open.keep)))
                // ⌘↩ saves (`sendsOn`). Taken before the text area, which would put a line break in first.
                .capture_action(cx.listener(move |this, action: &Enter, window, cx| {
                    if action.secondary {
                        cx.stop_propagation();
                        this.save_note(&sent_key, window, cx);
                    }
                }))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .pt(look.length(token::SPACE_2))
                .pb(look.length(token::SPACE_3))
                .child(labelled(field, Role::TextInput, LABEL))
                .child(div().flex().justify_end().gap(look.length(token::SPACE_2)).child(discard).child(cancel).child(labelled(save, Role::Button, "Save note"))),
            Role::Form,
            LABEL,
        )
        .into_any_element()
    }

    /// The Job that holds the pull request, by id and title, where one does (`owner`).
    fn note_holder(&self, pull: &Pull, cx: &gpui::App) -> Option<(String, String)> {
        if !pull.held() {
            return None;
        }
        let title = self.record(&pull.job, cx).and_then(|record| record.title.clone()).unwrap_or_else(|| pull.job.clone());
        Some((pull.job.clone(), title))
    }

    /// The running Jobs the notes can go to instead, by id and title (`others`).
    fn note_others(&self, holder: Option<&str>, cx: &gpui::App) -> Vec<(String, String)> {
        self.list
            .read(cx)
            .records()
            .iter()
            .filter(|record| record.ended_at.is_none() && Some(record.id.as_str()) != holder)
            .take(super::pop::NUMBERED.len())
            .map(|record| (record.id.as_str().to_string(), record.title.clone().unwrap_or_else(|| record.id.as_str().to_string())))
            .collect()
    }

    /// What waits to be sent, and where (`NotesBar`), at the right of the strip under the head: the face sends to
    /// the Job that holds the pull request, and the caret lists the other running Jobs. Where none holds it the face
    /// is off and the caret alone is live. The count opens the list of his notes under the strip.
    pub(super) fn notes_bar(&self, panel: &PullPanel, pull: &Pull, look: &Look, cx: &Context<Self>) -> Option<(AnyElement, Option<AnyElement>)> {
        let count = self.pull_notes(panel).iter().filter(|note| unsent(note)).count();
        let holder = self.note_holder(pull, cx);
        let others = self.note_others(holder.as_ref().map(|(id, _)| id.as_str()), cx);
        let sends = count > 0 && (holder.is_some() || !others.is_empty());
        let rows = self.notes_rows(panel);
        if count == 0 && rows.is_empty() {
            return None;
        }
        let notes = if count == 1 { "1 note".to_string() } else { format!("{count} notes") };
        let said = match &holder {
            Some((_, title)) => format!("{notes} for {title}"),
            None => format!("{notes} kept, choose a job"),
        };
        let said = if count > 0 { said } else { "Notes off the diff".to_string() };
        let open = panel.notes_open;
        let counter = labelled(
            div()
                .id("notes-count")
                .flex()
                .min_w_0()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_CONTROL_SM))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("Show or hide the list of notes \u{b7} N"))
                .on_click(cx.listener(|this, _, window, cx| this.toggle_notes_list(window, cx)))
                .child(div().min_w_0().truncate().child(SharedString::from(said.clone())))
                .child(glyph(look, if open { "chevron-up" } else { "chevron-down" }, Size::Small, look.color(token::FG_MUTED))),
            Role::Button,
            said,
        );
        let list = open.then(|| self.pull_notes_list(panel, &rows, look, cx));
        let face = labelled(
            small_button(look, "notes-send", "Send to job", true, holder.is_some())
                .rounded_r(px(0.))
                .when_some(holder.clone(), |button, (id, title)| button.on_click(cx.listener(move |this, _, window, cx| this.send_notes(id.clone(), title.clone(), window, cx)))),
            Role::Button,
            "Send to job",
        );
        let menu_others = others.clone();
        let caret = labelled(
            small_button(look, "notes-send-menu", "", true, !others.is_empty())
                .px(look.length(token::SPACE_2))
                .rounded_l(px(0.))
                .border_l(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BG_BASE))
                .child(glyph(look, "chevron-down", Size::Small, look.color(token::TEXT_ON_ACCENT)))
                .when(!others.is_empty(), |button| {
                    button.on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                        let entries: Vec<Entry> = menu_others
                            .iter()
                            .zip(super::pop::NUMBERED)
                            .map(|((_, title), id)| Entry::Act { id, label: title.clone().into(), icon: None, danger: false })
                            .collect();
                        let picks = menu_others.clone();
                        this.open_button_menu(
                            "Send to a job",
                            entries,
                            event.position(),
                            None,
                            move |this, id, window, cx| {
                                if let Some((to, title)) = super::pop::NUMBERED.iter().position(|one| *one == id).and_then(|at| picks.get(at)) {
                                    this.send_notes(to.clone(), title.clone(), window, cx);
                                }
                            },
                            window,
                            cx,
                        );
                    }))
                }),
            Role::Button,
            "Send to a job",
        );
        let bar = labelled(
            div()
                .id("notes-bar")
                .flex()
                .min_w_0()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_CONTROL_LG))
                .pl(look.length(token::SPACE_3))
                .pr(look.length(token::SPACE_1))
                .rounded(look.length(token::RADIUS_MD))
                .border(px(1.))
                .border_dashed()
                .border_color(look.color(token::YOU_EDGE))
                .text_size(look.length(token::TEXT_XS))
                .child(counter)
                .children(sends.then(|| div().flex().flex_none().child(face).child(caret))),
            Role::Group,
            "Notes for the job",
        )
        .into_any_element();
        Some((bar, list))
    }

    /// Folds the notes a Job resolved away, or draws them again (`ResolvedToggle`). Drawn only where one has.
    pub(super) fn notes_resolved_toggle(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let resolved = self.pull_notes(panel).iter().filter(|note| note.status == NoteStatus::Done).count();
        if resolved == 0 {
            return None;
        }
        let shown = panel.notes_resolved;
        let said = if shown { "Hide resolved".to_string() } else { format!("Show resolved ({resolved})") };
        Some(
            div()
                .flex()
                .child(labelled(
                    small_button(look, "notes-resolved", &said, false, true).on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(panel) = this.pull_panel_mut() {
                            panel.notes_resolved = !shown;
                        }
                        cx.notify();
                    })),
                    Role::Button,
                    said.clone(),
                ))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: &str, path: &str, line: u32, side: NoteSide, body: &str) -> PullRequestNote {
        PullRequestNote { id: id.into(), repository: "a/b".into(), number: 7, path: path.into(), line, side, body: body.into(), status: NoteStatus::Open, sent_to: None, sent_title: None, sent_at: None, created_at: String::new() }
    }

    /// #2209 made large: sixty files of four hundred changed lines each, the pull request the owner
    /// found slow, in the Files tab.
    fn large_pull(cx: &mut gpui::TestAppContext) -> (Entity<JobView>, &mut gpui::VisualTestContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
        });
        redraw(cx);
        view.update_in(cx, |view, window, cx| {
            let panel = view.pull_panel_mut().expect("the panel is open");
            let key = panel.patches_key().expect("the pull request has a repository");
            let manifest = ipc::ManifestId::carried(panel.pull.manifest.clone().unwrap_or_default());
            let paths: Vec<String> = (0..60).map(|at| format!("src/large/file_{at:02}.rs")).collect();
            if let Some(Ok(page)) = panel.page.as_mut() {
                page.files = paths.iter().map(|path| ipc::PullRequestFile { path: path.clone(), additions: 200, deletions: 200, status: ipc::PullRequestFileStatus::Modified }).collect();
                page.threads.clear();
            }
            let patch = |at: usize| {
                let mut rows = vec!["@@ -1,200 +1,200 @@".to_string()];
                rows.extend((0..200).map(|line| format!("-    let value_{at}_{line} = reading.take(\"{line}\").unwrap_or_default();")));
                rows.extend((0..200).map(|line| format!("+    let value_{at}_{line} = reading.take(\"{line}\").unwrap_or_else(|| fallback({line}));")));
                rows.join("\n")
            };
            let files = paths.iter().enumerate().map(|(at, path)| ipc::PullRequestFilePatch { manifest_id: manifest.clone(), number: 2209, path: path.clone(), patch: Some(patch(at)), said: None, blob: None }).collect();
            view.panes.patches.insert(key.clone(), Ok(ipc::PullRequestFilePatches { files }));
            view.panes.notes.insert(key, Vec::new());
            view.pull_tab(super::super::pr_panel::PullTab::Files, window, cx);
        });
        redraw(cx);
        (view, cx)
    }

    /// The gutters drawn in the last frame: one per changed line built.
    fn gutters(cx: &mut gpui::VisualTestContext) -> usize {
        super::super::parts_fold::drawn_like(cx, Role::Button, LABEL).len()
    }

    #[gpui::test]
    fn a_large_pull_request_draws_the_lines_near_the_view_and_a_keystroke_rebuilds_no_more(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::redraw;
        let (view, cx) = large_pull(cx);
        let mut frames = Vec::new();
        for _ in 0..3 {
            frames.push(cx.update(|window, cx| {
                window.refresh();
                let start = std::time::Instant::now();
                window.draw(cx).clear(cx);
                start.elapsed()
            }));
        }
        let drawn = gutters(cx);
        view.update_in(cx, |view, window, cx| view.open_note_box("src/large/file_00.rs".into(), 1, (1, NoteSide::Left), None, window, cx));
        redraw(cx);
        let mut keys = Vec::new();
        for letter in ["a", "b", "c"] {
            let start = std::time::Instant::now();
            cx.simulate_input(letter);
            cx.update(|window, cx| window.draw(cx).clear(cx));
            keys.push(start.elapsed());
        }
        let typed_drawn = gutters(cx);
        let typed = view.read_with(cx, |view, cx| view.pull_panel().and_then(|panel| panel.note_boxes.first()).map(|open| open.input.read(cx).value().to_string()));
        let said = format!("{drawn} gutters drawn, {typed_drawn} while typing; a Files frame took {frames:?}; a keystroke with its frame took {keys:?}");
        assert_eq!(typed.as_deref(), Some("abc"), "the keys reach the note box: {said}");
        // 24,000 changed lines: a frame builds the ones near the view, typing included.
        assert!(drawn < 1000 && typed_drawn < 1000, "only the lines near the view are drawn: {said}");
        let file = |cx: &mut gpui::VisualTestContext, path: &str| cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Group, path).map(|one| one.bounds)).unwrap_or_else(|| panic!("{path} was not drawn"));
        let last = "src/large/file_59.rs";
        let far = file(cx, last);
        let line = format!("{LABEL} on +    let value_59_199 = reading.take(\"199\").unwrap_or_else(|| fallback(199));");
        assert!(!super::super::parts_fold::drawn(cx, Role::Button, &line), "the last file's lines are far from the view");
        view.update(cx, |view, _| view.pull_panel().expect("the panel is open").scroll.set_offset(gpui::point(px(0.), px(-1_000_000.))));
        redraw(cx);
        assert!(super::super::parts_fold::drawn(cx, Role::Button, &line), "scrolled to the end, its last line is drawn");
        let near = file(cx, last);
        assert!((near.size.height - far.size.height).abs() < px(0.5), "a file stands as high blank as drawn, so nothing jumps: {far:?}, {near:?}");
    }

    /// #2209 open on Files, its notes the scenario's: one resolved on a drawn line, one on a line a push took away.
    fn files_of_2209(cx: &mut gpui::TestAppContext) -> (Entity<JobView>, &mut gpui::VisualTestContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(px(2400.), px(900.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(super::super::pr_panel::PullTab::Files, window, cx);
        });
        redraw(cx);
        (view, cx)
    }

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds)).unwrap_or_else(|| panic!("{name} was not drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        super::super::parts_fold::redraw(cx);
    }

    /// #2209 open on Files with a second unsent note on a drawn line, so the notes bar says two.
    fn two_unsent(cx: &mut gpui::TestAppContext) -> (Entity<JobView>, &mut gpui::VisualTestContext) {
        let (view, cx) = files_of_2209(cx);
        view.update(cx, |view, _| {
            let mut held = note("note-u1", "crates/config/settings.toml", 15, NoteSide::Right, "Name the panel.\nSecond line stays out of the row.");
            held.repository = "armada".into();
            held.number = 2209;
            view.panes.notes.entry("armada#2209".into()).or_default().push(held);
        });
        super::super::parts_fold::redraw(cx);
        (view, cx)
    }

    fn ids(view: &Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Vec<String> {
        view.read_with(cx, |view, _| view.panes.notes.get("armada#2209").map(|notes| notes.iter().map(|note| note.id.clone()).collect::<Vec<_>>()).unwrap_or_default())
    }

    #[gpui::test]
    fn the_notes_count_opens_a_list_of_every_unsent_note_and_its_bin_removes_that_one(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, drawn_like};
        let (view, cx) = two_unsent(cx);
        assert_eq!(ids(&view, cx), ["note-r1", "note-s1", "note-u1"]);
        assert!(!drawn(cx, Role::List, "Notes on this pull request"), "the list is shut until the count is pressed");
        let count = drawn_like(cx, Role::Button, "2 notes").into_iter().next().expect("the bar counts two notes");
        press(cx, Role::Button, &count);
        assert!(drawn(cx, Role::ListItem, "crates/config/settings.toml:15 Name the panel."), "a note on a drawn line is listed by its place and first line");
        assert!(drawn(cx, Role::ListItem, "apps/desktop/src/main/forge.ts:52 Open the panel on the pull request's own tab."), "a note off the diff has its own section");
        assert!(!drawn(cx, Role::ListItem, "crates/config/settings.toml:15 Say which panel opens: the side panel."), "a note a Job resolved is not unsent");
        press(cx, Role::Button, "Remove the note on apps/desktop/src/main/forge.ts:52");
        assert_eq!(ids(&view, cx), ["note-r1", "note-u1"], "the bin removes that one note at once");
        assert!(drawn(cx, Role::ListItem, "crates/config/settings.toml:15 Name the panel."), "the list stays open for the rest");
        press(cx, Role::Button, "Remove the note on crates/config/settings.toml:15");
        assert_eq!(ids(&view, cx), ["note-r1"]);
        assert!(!drawn(cx, Role::List, "Notes on this pull request"), "with none left the list goes");
        assert!(drawn_like(cx, Role::Button, "1 note").is_empty() && drawn_like(cx, Role::Button, "Notes off the diff").is_empty(), "and so does the count");
    }

    #[gpui::test]
    fn the_arrows_move_through_the_notes_list_enter_goes_to_a_note_backspace_removes_it_and_escape_shuts_the_list(cx: &mut gpui::TestAppContext) {
        let (view, cx) = two_unsent(cx);
        view.update_in(cx, |view, window, cx| view.toggle_notes_list(window, cx));
        super::super::parts_fold::redraw(cx);
        let at = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, _| view.pull_panel().map(|panel| panel.notes_at));
        assert_eq!(at(&view, cx), Some(0));
        cx.simulate_keystrokes("down");
        assert_eq!(at(&view, cx), Some(1), "down moves to the note off the diff, the second row");
        cx.simulate_keystrokes("up");
        cx.simulate_keystrokes("enter");
        let landed = view.read_with(cx, |view, _| view.pull_panel().and_then(|panel| panel.land.as_ref().map(|land| (land.path.clone(), land.start))));
        assert_eq!(landed, Some(("crates/config/settings.toml".to_string(), 15)), "enter marks the first note's line on Files");
        cx.simulate_keystrokes("down");
        cx.simulate_keystrokes("backspace");
        assert_eq!(ids(&view, cx), ["note-r1", "note-u1"], "backspace removes the note the keys are on");
        cx.simulate_keystrokes("escape");
        let state = view.read_with(cx, |view, _| view.pull_panel().map(|panel| panel.notes_open));
        assert_eq!(state, Some(false), "escape shuts the list and leaves the panel open");
    }

    #[gpui::test]
    fn discard_in_a_note_box_forgets_its_words_where_cancel_keeps_them(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::redraw;
        let (view, cx) = files_of_2209(cx);
        let path = "apps/desktop/src/main/forge.ts";
        let open = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| {
            view.update_in(cx, |view, window, cx| view.open_note_box(path.into(), 1, (30, NoteSide::Right), None, window, cx));
            redraw(cx);
        };
        let written = |view: &Entity<JobView>, cx: &mut gpui::VisualTestContext| view.read_with(cx, |view, cx| view.pull_panel().and_then(|panel| panel.note_boxes.first()).map(|open| (open.keep.clone(), open.input.read(cx).value().to_string())));
        open(&view, cx);
        cx.simulate_input("Not this after all");
        redraw(cx);
        let (keep, _) = written(&view, cx).expect("the box is open");
        view.update_in(cx, |view, window, cx| view.cancel_note(&keep, window, cx));
        redraw(cx);
        open(&view, cx);
        assert_eq!(written(&view, cx).map(|(_, words)| words).as_deref(), Some("Not this after all"), "Cancel keeps the words");
        press(cx, Role::Button, "Discard");
        assert_eq!(written(&view, cx), None, "Discard closes the box");
        assert_eq!(view.read_with(cx, |view, _| view.draft_words(&keep)), "", "and forgets its words");
        open(&view, cx);
        assert_eq!(written(&view, cx).map(|(_, words)| words).as_deref(), Some(""), "the box opens empty");
    }

    #[test]
    fn the_message_numbers_each_note_with_its_file_line_and_id() {
        let one = note("n1", "src/a.rs", 4, NoteSide::Right, "Name it.");
        let two = note("n2", "src/b.rs", 9, NoteSide::Left, "Keep this.");
        let said = message_of(7, &[&one, &two]);
        assert!(said.starts_with("Notes on #7 from the owner, kept on his Mac and not posted to the pull request."));
        assert!(said.contains("1. src/a.rs:4 [n1]: Name it."));
        assert!(said.contains("2. src/b.rs:9 on the removed line [n2]: Keep this."));
    }
}
