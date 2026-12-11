//! The picture a Job last showed before it said it was done: read from Fleet once for each claim, drawn small beside the
//! done card's summary, and opened large by a press.

use gpui::{div, prelude::*, AnyElement, Context, Role, SharedString, Window};
use ipc::{LeadPicture, ThreadItem, ThreadSketch};

use super::look_dock::{Lead, Still};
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
            move |_| crate::data_source::get().lead_picture(&mocked),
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
}
