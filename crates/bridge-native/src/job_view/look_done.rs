//! The picture a Job last showed before it said it was done: read from Fleet once for each claim, drawn small beside the
//! done card's summary, and opened large by a press. In Look the card also carries an Also line with a chip for each other form
//! the Job made. **Listen** is a chip that is drawn off: it has nothing to speak with until Listen is built.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString, Window};
use ipc::{LeadPicture, ThreadItem, ThreadSketch};

use super::look_dock::{Lead, Still};
use super::look_mix::{also, Form, Produced};
use super::pictures::natural_size;
use super::rows::{glyph, tip, Size};
use super::wire::encoded;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::scene::{Clock, Fit, Lens};

/// The sketch card the Job drew under this title: the pinned one, else the newest in the thread.
fn card_titled<'a>(head: &'a ipc::ThreadHead, items: &'a [ThreadItem], title: &str) -> Option<&'a ThreadSketch> {
    head.sketch.as_ref().filter(|card| card.title == title).or_else(|| {
        items.iter().rev().find_map(|item| match item {
            ThreadItem::Sketch(card) if card.title == title => Some(card),
            _ => None,
        })
    })
}

impl JobView {
    /// Ask Fleet which picture a Job that said it is done last showed. Once for each time it said so.
    pub(super) fn want_lead(&mut self, id: &SharedString, cx: &mut Context<Self>) {
        let Some(since) = self.record(id, cx).and_then(|record| record.done_since.as_ref().map(|since| since.as_str().to_string())) else { return };
        if !self.bands_of(id, cx).end || self.pages.get(id).is_none_or(|page| page.dock.looked.lead_for.as_deref() == Some(since.as_str())) {
            return;
        }
        if let Some(page) = self.pages.get_mut(id) {
            page.dock.looked.lead_for = Some(since);
            page.dock.looked.lead = Lead::Asked;
        }
        let (job, mocked) = (id.clone(), id.to_string());
        self.fetch(
            format!("/sessions/lead_picture?session_id={}", encoded(id)),
            cx,
            move |this, answer, cx| {
                // A 404 is a Job that showed none, and so is an answer that does not read.
                let lead = answer.ok().filter(|(status, _)| (200..300).contains(status)).and_then(|(_, bytes)| ipc::decode::<LeadPicture>("LeadPicture", &bytes).ok());
                if let Some(LeadPicture::Image { path }) = &lead {
                    this.read_still(job.clone(), format!("lead:{path}"), Self::still_path(&job, path), cx);
                }
                if let Some(page) = this.pages.get_mut(&job) {
                    page.dock.looked.lead = lead.map_or(Lead::Absent, Lead::Is);
                }
                cx.notify();
            },
            move |_| crate::mock::lead_picture(&mocked),
        );
    }

    /// The picture the Job last showed, small at the head of the done card's result: a press opens it large, or for a window
    /// starts the walk. Its shape while Fleet is asked, and nothing where the Job showed none.
    pub(super) fn lead_thumb(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let looked = &self.dock_of(id)?.looked;
        let (wide, tall) = (look.length(token::SPACE_12) * 1.5, look.length(token::SPACE_12));
        let frame = |name: String, inner: Option<AnyElement>| {
            labelled(
                div()
                    .id("done-thumb")
                    .flex_none()
                    .w(wide)
                    .h(tall)
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::BORDER_SUBTLE))
                    .bg(look.color(token::SURFACE_WELL))
                    .overflow_hidden()
                    .cursor_pointer()
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .tooltip(tip(name.clone()))
                    .children(inner)
                    .on_click(cx.listener(|this, _, window, cx| this.open_lead(window, cx))),
                Role::Button,
                name,
            )
            .into_any_element()
        };
        match &looked.lead {
            Lead::Asked => Some(crate::settings::view::bone(look, wide, tall).into_any_element()),
            Lead::Unasked | Lead::Absent => None,
            Lead::Is(LeadPicture::Sketch { title }) => {
                let card = self.thread(id, cx).and_then(|held| card_titled(&held.head, &held.items, title));
                let drawn = card
                    .map(|card| super::cards::shown_scene(card, None))
                    .and_then(|(key, scene)| scene.map(|scene| crate::scene::view(key.into(), scene, Fit::Preview, Clock::default(), Lens::default()).into_any_element()));
                Some(frame(format!("Open {title} large"), drawn))
            }
            Lead::Is(LeadPicture::Image { path }) => {
                let name = path.rsplit('/').next().unwrap_or(path).to_string();
                let image = match looked.stills.get(&format!("lead:{path}")) {
                    // A picture of a kind native cannot draw (svg, heic) reads as none.
                    Some(Still::Unread) => return None,
                    Some(Still::Ready(image)) => Some(gpui::img(image.clone()).size_full().object_fit(gpui::ObjectFit::Contain).into_any_element()),
                    _ => None,
                };
                Some(frame(format!("Open {name} large"), image))
            }
            Lead::Is(LeadPicture::Window { .. }) => Some(frame("Walk it".into(), Some(glyph(look, "footprints", Size::Mark, look.color(token::FG_MUTED)).into_any_element()))),
        }
    }

    /// The lead picture opened large: a sketch in the sketch reader, a file over the window as a sent picture is.
    fn open_lead(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.shown.clone() else { return };
        let Some(Lead::Is(lead)) = self.dock_of(&id).map(|dock| dock.looked.lead.clone()) else { return };
        match lead {
            LeadPicture::Sketch { title } => {
                let card = self.thread(&id, cx).and_then(|held| card_titled(&held.head, &held.items, &title)).map(|card| card.id.clone());
                if let Some(card) = card {
                    self.read_sketch(&card, &card, window, cx);
                }
            }
            LeadPicture::Image { path } => {
                let image = match self.dock_of(&id).and_then(|dock| dock.looked.stills.get(&format!("lead:{path}"))) {
                    Some(Still::Ready(image)) => Some(image.clone()),
                    _ => None,
                };
                if let Some(image) = image {
                    let natural = natural_size(&image.bytes).map_or(gpui::size(960., 600.), |(w, h)| gpui::size(w as f32, h as f32));
                    let name = path.rsplit('/').next().unwrap_or(&path).to_string();
                    self.open_picture(image, natural, name.into(), window, cx);
                }
            }
            LeadPicture::Window { url } => self.press_walk(&url, window, cx),
        }
    }

    /// Also: a chip for each other form the Job produced, under the card's summary. Only in Look, and not at all where the Job
    /// produced none.
    pub(super) fn look_also(&self, id: &SharedString, summary: bool, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        if !crate::ways::looks() {
            return None;
        }
        // A picture of a kind native cannot draw (svg, heic) reads as none: no Picture chip.
        let picture = self.dock_of(id).is_some_and(|dock| match &dock.looked.lead {
            Lead::Is(LeadPicture::Image { path }) => !matches!(dock.looked.stills.get(&format!("lead:{path}")), Some(Still::Unread)),
            Lead::Is(LeadPicture::Sketch { .. }) => true,
            _ => false,
        });
        let page = self.thread(id, cx).and_then(|held| {
            held.items.iter().rev().find_map(|item| match item {
                ThreadItem::Document(card) => Some(card.page.clone()),
                _ => None,
            })
        });
        let forms = also(Produced { page: page.is_some(), picture, summary });
        if forms.is_empty() {
            return None;
        }
        let chip = |id: &'static str, icon: &'static str, said: &'static str, on: bool| {
            let press = div()
                .id(id)
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_CONTROL_SM))
                .px(look.length(token::SPACE_3))
                .rounded_full()
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::SURFACE_CARD))
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(glyph(look, icon, Size::Mark, look.color(token::FG_MUTED)))
                .child(said);
            if on {
                press.cursor_pointer().hover(|style| style.bg(look.color(token::BG_HOVER)))
            } else {
                press.opacity(0.4)
            }
        };
        let chips = forms.iter().map(|form| match form {
            Form::Page => {
                let page = page.clone();
                labelled(
                    chip("done-also-page", "file-text", "Page", true).on_click(cx.listener(move |this, _, window, cx| {
                        if let Some(page) = &page {
                            this.open_document(page, window, cx);
                        }
                    })),
                    Role::Button,
                    "Page",
                )
                .into_any_element()
            }
            Form::Picture => labelled(chip("done-also-picture", "image", "Picture", true).on_click(cx.listener(|this, _, window, cx| this.open_lead(window, cx))), Role::Button, "Picture").into_any_element(),
            // Nothing speaks yet: the chip is drawn off, with the reason where the pointer rests.
            Form::Listen => labelled(chip("done-also-listen", "volume-2", "Listen", false).tooltip(tip("Listen is not available yet")), Role::Button, "Listen").into_any_element(),
        });
        Some(
            labelled(
                div()
                    .id("done-also")
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Also"))
                    .children(chips),
                Role::Group,
                "Also",
            )
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui::{px, size, Role};

    use super::super::parts_fold::{drawn, rooted_job};

    #[gpui::test]
    fn a_done_card_in_look_ends_with_its_also_line(cx: &mut gpui::TestAppContext) {
        let (_, cx) = rooted_job(cx, "ways-look", "mock-02", size(px(1100.), px(820.)), |_| {});
        assert!(drawn(cx, Role::Group, "Also"), "the card ends with the forms the result can be taken in");
        assert!(drawn(cx, Role::Button, "Picture"), "the picture the Job showed is one");
        assert!(drawn(cx, Role::Button, "Listen"), "Listen stands, drawn off");
        assert!(!drawn(cx, Role::Button, "Page"), "the Job wrote no document, so no Page");
    }
}
