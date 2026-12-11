//! Explain: one press asks the Job that owns an ask to explain it in plain words, with nothing typed (his ask of 4 Dec 2026).
//! It sits beside every Discuss and on every other ask. The press goes as his message to that Job, naming the item on screen,
//! and the talk under the item opens at once with his ask and Explaining. On mock data a canned answer comes after a short
//! wait; on a Fleet the answer lands in the thread, and bringing it into the talk is the build step after his walk.

use std::time::Duration;

use gpui::{div, prelude::*, AnyElement, Context, Focusable as _, SharedString, Task, Window};

use super::acts::{button, Mode, Tone, SHEET};
use super::deck_quiz::{talk, Said};
use super::rows::{glyph, tip, Size};
use super::JobView;
use crate::look::{token, Look};

/// The registry's `circle-help`, which the lucide set the app ships names `circle-question-mark`.
pub(super) const GLYPH: &str = "circle-question-mark";
pub(super) const TIP: &str = "Ask the Job to explain this in plain words";
/// Discuss: two speech bubbles, the registry's mark for a talk about one thing, as on the Q&A tab.
pub(super) const DISCUSS_GLYPH: &str = "messages-square";
pub(super) const DISCUSS_TIP: &str = "Ask the Job a question about this";
const DISCUSS_PLACEHOLDER: &str = "Ask a question";
/// How long the mock's Job takes to answer.
const MOCK_WAIT: Duration = Duration::from_millis(1200);

/// The talk Explain opened under an ask, kept on the shown Job's dock by the ask's key.
pub(super) struct Explained {
    pub owner: String,
    pub with: Option<String>,
    pub item: Option<String>,
    pub lines: Vec<(Said, String)>,
    pub waiting: bool,
    pub refused: Option<SharedString>,
    _answer: Option<Task<()>>,
}

/// What a press of Explain asks about.
#[derive(Clone)]
pub(super) struct Ask {
    /// Where its talk is kept: the ask it stands under.
    pub key: String,
    /// The ask's own words.
    pub about: String,
    /// The Job that owns the ask, which the message goes to.
    pub owner: String,
    /// That Job's title, where it is not the Job shown: the talk's head names it.
    pub with: Option<String>,
    /// The waiting item on screen, which Fleet names ahead of his words to the agent.
    pub item: Option<String>,
    /// The ask has a talk of its own already, a quiz question's, so no second box opens.
    pub own_talk: bool,
}

/// The key a question of a deck keeps its Explain under.
pub(super) fn deck_key(key: &str, front: usize) -> String {
    format!("deck:{key}:{front}")
}

/// The key a walk's card keeps its Explain under.
pub(super) fn walk_key(url: &str) -> String {
    format!("walk:{url}")
}

fn reply_key(key: &str) -> String {
    format!("dtalk:explain:{key}")
}

/// Explain as a card's small button draws it: its glyph, then the word.
pub(super) fn small_button(look: &Look, id: SharedString, tone: Tone) -> gpui::Stateful<gpui::Div> {
    button(look, id, "Explain", tone, false, None, true)
        .flex_row_reverse()
        .child(glyph(look, GLYPH, Size::Small, look.color(token::FG_MUTED)))
        .tab_index(0)
        .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
        .tooltip(tip(TIP))
}

impl JobView {
    /// The talk Explain opened under `key` on the shown Job.
    pub(super) fn explained(&self, key: &str) -> Option<&Explained> {
        let shown = self.shown.as_ref()?;
        self.dock_of(shown)?.explains.get(key)
    }

    /// Whether the keys are in the box of a talk Explain opened: a card's own keys, its numbers and Space, are his words there.
    pub(super) fn explain_typing(&self, window: &Window, cx: &gpui::App) -> bool {
        let Some(page) = self.shown.as_ref().and_then(|job| self.pages.get(job)) else { return false };
        page.cards.boxes.iter().filter(|(key, _)| key.starts_with("dtalk:explain:")).any(|(_, area)| area.read(cx).focus_handle(cx).contains_focused(window, cx))
    }

    /// An Explain on an ask `owner` holds: its talk's head names that Job where it is not the one shown, as a started Job's is.
    pub(super) fn explain_ask(&self, key: String, about: String, owner: String, item: Option<String>, cx: &gpui::App) -> Ask {
        let with = (self.shown.as_deref() != Some(owner.as_str())).then(|| self.record(&owner, cx).and_then(|record| record.title.clone())).flatten();
        Ask { key, about, owner, with, item, own_talk: false }
    }

    /// Explain pressed: his ask stands in the talk at once with Explaining under it, and goes to the Job. Pressed again, the
    /// talk's box takes the keys.
    pub(super) fn explain(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.shown.clone() else { return };
        // A talk Discuss opened with nothing said yet still takes Explain's ask.
        if self.explained(&ask.key).is_none_or(|held| held.lines.is_empty()) {
            let text = format!("Explain this in plain words: {}", ask.about);
            if let Some(dock) = self.dock_mut() {
                let held = Explained { owner: ask.owner.clone(), with: ask.with.clone(), item: ask.item.clone(), lines: vec![(Said::You, text.clone())], waiting: true, refused: None, _answer: None };
                dock.explains.insert(ask.key.clone(), held);
            }
            self.explain_send(&page, &ask.key, text, crate::data_source::get().explanation(&ask.about), window, cx);
        }
        if !ask.own_talk {
            self.open_box(SHEET, &reply_key(&ask.key), Mode::Note, "", window, cx);
        }
        self.card_changed(SHEET, cx);
    }

    /// Discuss pressed (his ask of 4 Dec 2026): the same talk opens under the ask with nothing sent, its box taking the keys, and
    /// his first words go as Enter sends a follow-up. Where Explain opened the talk already, the press only puts the caret there.
    pub(super) fn discuss(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        let fresh = self.explained(&ask.key).is_none();
        if fresh {
            if let Some(dock) = self.dock_mut() {
                let held = Explained { owner: ask.owner.clone(), with: ask.with.clone(), item: ask.item.clone(), lines: Vec::new(), waiting: false, refused: None, _answer: None };
                dock.explains.insert(ask.key.clone(), held);
            }
        }
        let box_key = reply_key(&ask.key);
        self.open_box(SHEET, &box_key, Mode::Note, "", window, cx);
        if fresh {
            let area = self.shown.as_ref().and_then(|page| self.pages.get(page)).and_then(|page| page.cards.boxes.get(&format!("{box_key}:{:?}", Mode::Note)).cloned());
            if let Some(area) = area {
                area.update(cx, |area, cx| area.set_placeholder(DISCUSS_PLACEHOLDER, window, cx));
            }
        }
        self.card_changed(SHEET, cx);
    }

    /// Enter in the talk's box: his follow-up goes to the same Job, and the box empties.
    fn explain_say(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.shown.clone() else { return };
        let box_key = reply_key(key);
        let text = self.typed_in(&box_key, Mode::Note, cx).trim().to_string();
        if text.is_empty() {
            return;
        }
        let Some(held) = self.dock_mut().and_then(|dock| dock.explains.get_mut(key)) else { return };
        held.lines.push((Said::You, text.clone()));
        held.waiting = true;
        held.refused = None;
        self.explain_send(&page, key, text, crate::data_source::get().explanation_again(), window, cx);
        let area = self.pages.get(&page).and_then(|page| page.cards.boxes.get(&format!("{box_key}:{:?}", Mode::Note)).cloned());
        if let Some(area) = area {
            area.update(cx, |area, cx| area.set_value("", window, cx));
        }
        self.card_changed(SHEET, cx);
    }

    /// His words go to the owning Job as his message, naming the item on screen. A refusal ends Explaining and says why under
    /// the talk. On mock data `mock` is the Job's answer, after a short wait.
    fn explain_send(&mut self, page: &SharedString, key: &str, text: String, mock: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.pages.get(page).and_then(|one| one.dock.explains.get(key)) else { return };
        let body = ipc::encode(&ipc::SendSessionMessageBody {
            message: ipc::SendSessionMessage { session_id: ipc::SessionId::carried(held.owner.clone()), text, attachments: Vec::new(), mentions: Vec::new(), sketches: Vec::new() },
            aim: None,
            on_screen: held.item.clone(),
        });
        let (back, refused) = (page.clone(), key.to_string());
        self.post(
            super::composer::MESSAGE.into(),
            body,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                if let Err(why) = answer {
                    if let Some(held) = this.pages.get_mut(&back).and_then(|one| one.dock.explains.get_mut(&refused)) {
                        held.waiting = false;
                        held.refused = Some(why.into());
                    }
                    this.card_changed(SHEET, cx);
                }
            }),
        );
        if self.fleet.is_some() {
            return;
        }
        let (back, answered) = (page.clone(), key.to_string());
        let task = cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MOCK_WAIT).await;
            let _ = this.update(cx, |this, cx| {
                if let Some(held) = this.pages.get_mut(&back).and_then(|one| one.dock.explains.get_mut(&answered)).filter(|held| held.waiting) {
                    held.lines.push((Said::Agent, mock));
                    held.waiting = false;
                }
                this.card_changed(SHEET, cx);
            });
        });
        if let Some(held) = self.pages.get_mut(page).and_then(|one| one.dock.explains.get_mut(key)) {
            held._answer = Some(task);
        }
    }

    /// The talk Explain opened under `key`: his ask, Explaining or the answer, and the box to follow up in.
    pub(super) fn explain_talk(&self, key: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let held = self.explained(key)?;
        let reply = self.box_of(&reply_key(key), Mode::Note, "Reply", look, cx).map(|boxed| {
            let say = key.to_string();
            div()
                .w_full()
                .child(boxed)
                .capture_action(cx.listener(move |this, action: &gpui_component::input::Enter, window, cx| {
                    if action.secondary {
                        return;
                    }
                    cx.stop_propagation();
                    this.explain_say(&say, window, cx);
                }))
                .into_any_element()
        });
        let refused = held.refused.clone().map(|why| super::acts::refusal(look, &format!("explain:{key}"), why));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_1))
                .child(talk(look, SharedString::from(format!("explain:{key}")), held.with.as_deref(), &held.lines, held.waiting, reply))
                .children(refused)
                .into_any_element(),
        )
    }
}
