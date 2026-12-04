//! His talk with the first mate about one of its items, drawn under the item on its card rather than down the thread
//! (`.armada/documents/first-mate-bridge.html`, 3 Dec 2026). The first mate sorts it: before it answers a message from his
//! box it joins a talk (`join_talk`), and Fleet stamps that talk on each reply. A message of his belongs where the reply after
//! it went; one not answered yet goes with the item it was sent over. Once the item is settled its talk is back in the thread,
//! where it was said. A reply that joined the plain conversation sets the item aside as one quiet line until he brings it back.

use std::collections::{HashMap, HashSet};

use gpui::{div, prelude::*, px, AnyElement, App, Context, FontWeight, Role, SharedString};
use ipc::{SessionRow, SessionVoice, ThreadItem};

use super::one_ask::Queued;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::tip;

/// Each message of the thread that belongs to an open item's talk, by row id, with the item. `front` is the item his unanswered
/// messages were sent over.
pub(super) fn talks_of(items: &[ThreadItem], open: &HashSet<&str>, front: Option<&str>) -> HashMap<String, String> {
    let mut talks = HashMap::new();
    let mut unanswered: Vec<&str> = Vec::new();
    for item in items {
        let ThreadItem::Row { row: SessionRow::Message { id, from, talk, .. } } = item else { continue };
        match from {
            SessionVoice::You => unanswered.push(id.as_str()),
            SessionVoice::Agent => {
                let talk = talk.as_deref().filter(|talk| open.contains(talk));
                for one in unanswered.drain(..).chain(std::iter::once(id.as_str())) {
                    if let Some(talk) = talk {
                        talks.insert(one.to_string(), talk.to_string());
                    }
                }
            }
            _ => {}
        }
    }
    if let Some(front) = front.filter(|front| open.contains(front)) {
        talks.extend(unanswered.into_iter().map(|one| (one.to_string(), front.to_string())));
    }
    talks
}

impl JobView {
    /// The talks of the first mate `job`'s open items, by row id. Empty on every other Job.
    pub(super) fn mate_talks(&self, job: &str, cx: &App) -> HashMap<String, String> {
        if !self.is_mate(job, cx) {
            return HashMap::new();
        }
        let (Some(record), Some(held)) = (self.record(job, cx), self.thread(job, cx)) else { return HashMap::new() };
        let open: HashSet<&str> = record.waiting_for.iter().map(|item| item.id.as_str()).collect();
        talks_of(&held.items, &open, self.mate_on_screen(job, cx).as_deref())
    }

    /// Whether row `ix` of `job`'s thread is drawn on the card of the item it is about, so the thread leaves it out.
    pub(super) fn on_mate_card(&self, job: &str, item: &ThreadItem, cx: &App) -> bool {
        let ThreadItem::Row { row: SessionRow::Message { id, .. } } = item else { return false };
        self.is_mate(job, cx) && self.mate_talks(job, cx).contains_key(id.as_str())
    }

    /// Whether the first mate went on to the plain conversation, so the item in front steps aside, unless he brought it back.
    pub(super) fn mate_aside(&self, job: &str, item: &str, cx: &App) -> bool {
        let plain = self.record(job, cx).and_then(|record| record.hosted.as_ref()).and_then(|hosted| hosted.talk.as_deref()) == Some("");
        plain && self.mate.back.as_deref() != Some(item)
    }

    /// The item set aside: one quiet line, pressed to bring it back.
    pub(super) fn mate_aside_line(&self, now: &Queued, look: &Look, cx: &Context<Self>) -> AnyElement {
        let item = now.item.id.clone();
        let line = div()
            .id("mate-aside")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_2))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .text_size(look.length(token::TEXT_SM))
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .hover(|style| style.text_color(look.color(token::FG_DEFAULT)))
            .tooltip(tip("Waiting while you talk. Press to bring it back"))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.mate.back = Some(item.clone());
                cx.notify();
            }))
            .child(crate::titlebar::parts::glyph("message-circle-question-mark", look.length(token::TEXT_SM), look.color(token::OPERATOR)))
            .child(div().min_w_0().truncate().child(SharedString::from(now.item.name.clone())));
        labelled(line, Role::Button, format!("Waiting: {}", now.item.name)).into_any_element()
    }

    /// His talk with the first mate about `item`, in the order it was said: his words and its replies, each under who said it.
    pub(super) fn mate_talk(&self, job: &str, item: &str, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let talks = self.mate_talks(job, cx);
        let held = self.thread(job, cx)?;
        let name = self.record(job, cx).and_then(|record| record.title.clone()).unwrap_or_else(|| "First mate".into());
        let said: Vec<AnyElement> = held
            .items
            .iter()
            .filter_map(|one| match one {
                ThreadItem::Row { row: SessionRow::Message { id, from, text, .. } } if talks.get(id.as_str()).is_some_and(|talk| talk == item) => Some((id, from, text)),
                _ => None,
            })
            .map(|(id, from, text)| {
                let you = matches!(from, SessionVoice::You);
                let words = if you {
                    div().text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(text.clone())).into_any_element()
                } else {
                    self.prose(format!("mate-talk:{id}"), text, look, cx)
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .min_w_0()
                    .child(
                        div()
                            .text_size(look.length(token::TEXT_2XS))
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .text_color(if you { look.color(token::FG_SUBTLE) } else { look.color(token::OPERATOR) })
                            .child(if you { SharedString::from("You") } else { SharedString::from(name.clone()) }),
                    )
                    .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).min_w_0().child(words))
                    .into_any_element()
            })
            .collect();
        if said.is_empty() {
            return None;
        }
        let talk = div()
            .id("mate-talk")
            .mt(look.length(token::SPACE_2))
            .pt(look.length(token::SPACE_3))
            .pl(look.length(token::SPACE_6))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_3))
            .children(said);
        Some(labelled(talk, Role::Group, "Talk about this").into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ipc::Instant;

    fn said(id: &str, from: SessionVoice, talk: Option<&str>) -> ThreadItem {
        ThreadItem::Row {
            row: SessionRow::Message {
                id: id.into(),
                at: Instant::carried("2026-12-03T20:00:00.000Z"),
                from,
                text: id.into(),
                files: vec![],
                tags: vec![],
                notice: None,
                queued: false,
                edited_at: None,
                aside: None,
                sketches: vec![],
                talk: talk.map(String::from),
            },
        }
    }

    #[test]
    fn his_words_go_where_the_reply_after_them_went_and_an_unanswered_one_goes_with_the_item_on_screen() {
        let items = vec![
            said("y1", SessionVoice::You, None),
            said("a1", SessionVoice::Agent, Some("cap")),
            said("y2", SessionVoice::You, None),
            said("a2", SessionVoice::Agent, Some("")),
            said("y3", SessionVoice::You, None),
            said("a3", SessionVoice::Agent, Some("settled")),
            said("y4", SessionVoice::You, None),
        ];
        let open: HashSet<&str> = ["cap"].into_iter().collect();
        let talks = talks_of(&items, &open, Some("cap"));
        let on = |id: &str| talks.get(id).map(String::as_str);
        assert_eq!((on("y1"), on("a1")), (Some("cap"), Some("cap")), "a question about the item and its answer go on its card");
        assert_eq!((on("y2"), on("a2")), (None, None), "the plain conversation stays in the thread");
        assert_eq!((on("y3"), on("a3")), (None, None), "a settled item's talk is back in the thread");
        assert_eq!(on("y4"), Some("cap"), "words not answered yet wait under the item they were sent over");
        assert!(talks_of(&items, &open, None).get("y4").is_none(), "with no item on screen they stay in the thread");
    }
}
