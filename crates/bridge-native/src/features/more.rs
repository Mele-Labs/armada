//! A section opened on its own by a card's Show more, in place of the page: a bar with Esc back and where it is, a Find box that
//! keeps its draft, and every row of the section, newest first, drawn as its card draws them. Return opens the row the keys are
//! on in full, with where it came from; Esc closes it, then goes back to the page with the keys on the card's Show more.

use gpui::{div, prelude::*, px, AnyElement, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Role, ScrollHandle, SharedString, Stateful, Subscription, Window};
use gpui_component::input::{Input, InputEvent, InputState};

use super::asks::{self, Spot};
use super::dossier::button;
use super::page::{FeaturePageView, Load, Region};
use super::page_model::{self, Body, Section, Source};
use super::page_view::{code_line, shell, written_block};
use super::read_rows;
use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::settings::view::{ghost_with, ring_colour, tip};
use crate::titlebar::parts::{glyph, kbd};

/// The section Show more opened, and where the keys are in it.
pub(super) struct More {
    pub section: Section,
    pub find: Entity<InputState>,
    pub rows: FocusHandle,
    /// The rows Find keeps, by their place among the section's.
    pub shown: Vec<usize>,
    /// The row the keys are on, among those shown.
    pub at: Option<usize>,
    /// Whether that row is open in full.
    pub open: bool,
    pub scroll: ScrollHandle,
    _find: Subscription,
}

impl FeaturePageView {
    /// Show more: the section `section` in place of the page, with the keys on its first row and Find holding what he last typed there.
    pub(super) fn open_more(&mut self, section: Section, window: &mut Window, cx: &mut Context<Self>) {
        if !self.has_footer(section) {
            return;
        }
        self.engage();
        self.section = section;
        let keep = format!("features:find:{}:{}:{}", self.project, self.slug, section.id());
        let find = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        if let Some(words) = crate::drafts::kept(&keep, cx) {
            find.update(cx, |state, cx| state.set_value(words, window, cx));
        }
        let sub = cx.subscribe_in(&find, window, move |this, state, event: &InputEvent, window, cx| match event {
            InputEvent::Change => {
                let text = state.read(cx).value().to_string();
                if text.is_empty() {
                    crate::drafts::clear(&keep, cx);
                } else {
                    crate::drafts::keep(&keep, &text, cx);
                }
                this.refind(cx);
            }
            InputEvent::PressEnter { .. } => this.focus_more_rows(window, cx),
            _ => {}
        });
        self.more = Some(More { section, find, rows: cx.focus_handle(), shown: Vec::new(), at: None, open: false, scroll: ScrollHandle::new(), _find: sub });
        self.refind(cx);
        self.focus_more_rows(window, cx);
    }

    /// Back to the page, with the keys on the Show more of the card it was opened from.
    pub(super) fn close_more(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(more) = self.more.take() else { return };
        self.section = more.section;
        self.row_at = None;
        self.rebuild(cx);
        self.focus_region(Region::Footer, window, cx);
    }

    /// Esc: the open row closes first, then the section goes back to the page.
    pub(super) fn more_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &mut self.more {
            Some(more) if more.open => {
                more.open = false;
                cx.notify();
            }
            Some(_) => self.close_more(window, cx),
            None => {}
        }
    }

    /// What Find keeps again, from the section as the page holds it now. The row the keys were on stays where Find still keeps it.
    pub(super) fn refind(&mut self, cx: &mut Context<Self>) {
        let Some(more) = &mut self.more else { return };
        let words = more.find.read(cx).value().to_string();
        let was = more.at.and_then(|at| more.shown.get(at).copied());
        more.shown = self.cards.get(&more.section).map(|body| page_model::found(body, &words)).unwrap_or_default();
        match was.and_then(|row| more.shown.iter().position(|one| *one == row)) {
            Some(at) => more.at = Some(at),
            None => {
                more.at = (!more.shown.is_empty()).then_some(0);
                more.open = false;
            }
        }
        cx.notify();
    }

    fn focus_more_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(more) = &mut self.more else { return };
        if more.at.is_none() && !more.shown.is_empty() {
            more.at = Some(0);
        }
        window.focus(&more.rows, cx);
        cx.notify();
    }

    fn focus_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(more) = &self.more else { return };
        let handle = more.find.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
        cx.notify();
    }

    fn step_more(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(more) = &mut self.more else { return };
        if more.shown.is_empty() {
            return;
        }
        let last = more.shown.len() as isize - 1;
        let next = more.at.map_or(0, |at| (at as isize + by).clamp(0, last)) as usize;
        if more.at != Some(next) {
            crate::ui_sounds::moved();
            more.open = false;
        }
        more.at = Some(next);
        more.scroll.scroll_to_item(next);
        cx.notify();
    }

    /// Return on a row: it opens in full, and on a row open already its source opens.
    fn press_more(&mut self, cx: &mut Context<Self>) {
        let Some(more) = &mut self.more else { return };
        let Some(row) = more.at.and_then(|at| more.shown.get(at).copied()) else { return };
        if !more.open {
            more.open = true;
            cx.notify();
            return;
        }
        let section = more.section;
        if let Some(source) = self.cards.get(&section).and_then(|body| page_model::source(body, row)) {
            self.open_source(source, cx);
        }
    }

    fn open_source(&mut self, source: Source, cx: &mut Context<Self>) {
        match source {
            Source::Job(job) => self.open_job(job, cx),
            Source::Design(key) => self.open_design_of(&key, cx),
        }
    }

    /// Where a row came from, where it names something that opens: a design Fleet names no Job for has nowhere to open.
    fn opens(&self, source: Option<Source>) -> Option<Source> {
        source.filter(|source| match source {
            Source::Job(_) => true,
            Source::Design(key) => self.design_job(key).is_some(),
        })
    }

    /// The registry's `features` acts while a section is open on its own. The project chips and Catch up stay the list's.
    pub(super) fn more_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some(more) = &self.more else { return };
        let on_rows = more.rows.is_focused(window);
        match act.id {
            "features_project" | "features_catch_up" => cx.propagate(),
            "features_move" if on_rows => self.step_more(if act.slot % 2 == 0 { 1 } else { -1 }, cx),
            "features_open" if on_rows => self.press_more(cx),
            "features_filter" => self.focus_find(window, cx),
            "features_pane" if on_rows => self.focus_find(window, cx),
            "features_pane" => self.focus_more_rows(window, cx),
            _ => {}
        }
    }

    // ---- drawing -----------------------------------------------------------------------------

    /// The row `at` of a section, drawn as its card draws it, and the name it is read by.
    fn deep_row(&self, section: Section, body: &Body, at: usize, id: SharedString, spot: Spot, look: &Look) -> Option<(Stateful<Div>, String)> {
        Some(match body {
            Body::Rows(rows) => {
                let row = rows.get(at)?;
                (asks::design(look, id, row, spot), row.title.clone())
            }
            Body::Reads(rows) => {
                let row = rows.get(at)?;
                (read_rows::read(look, id, row, spot, None), row.title.clone())
            }
            Body::Decisions(rows) => {
                let row = rows.get(at)?;
                (read_rows::decision(look, id, row, spot), row.question.clone())
            }
            Body::Code(code) => {
                let (path, tag) = *page_model::code_lines(code).get(at)?;
                (asks::frame(look, id.clone(), spot).child(code_line(look, &id, at, path, tag).flex_1().min_w_0()), path.to_string())
            }
            Body::Written(Some(written)) => {
                let block = written.blocks.get(at)?;
                (asks::frame(look, id, spot).child(div().flex_1().min_w_0().child(written_block(look, section, at, block, false))), block.text.clone())
            }
            Body::Written(None) => return None,
        })
    }

    /// The row the keys are on, open in full: every part of it whole, and a press that opens where it came from.
    fn open_row(&self, body: &Body, at: usize, place: usize, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let words = page_model::row_words(body, at);
        let name = words.first().cloned().unwrap_or_default();
        let mut text = div().flex_1().min_w_0().flex().flex_col().gap(look.length(token::SPACE_1));
        for (part, said) in words.into_iter().enumerate() {
            let line = div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).child(SharedString::from(said));
            text = text.child(if part == 0 { line.font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)) } else { line.text_color(look.color(token::FG_MUTED)) });
        }
        let source = self.opens(page_model::source(body, at)).map(|source| {
            let (words, said) = match &source {
                Source::Job(job) => ("Open the Job", format!("Open {}", self.titles.get(job).cloned().unwrap_or_else(|| "the Job it came from".into()))),
                Source::Design(_) => ("Open the design", "Open it in the Job that made it".to_string()),
            };
            let press = button(look, "feature-more-source", words, false, false, false, None).tooltip(tip(said)).on_click(cx.listener(move |this, _, _, cx| this.open_source(source.clone(), cx)));
            div().flex().items_center().gap(look.length(token::SPACE_2)).mt(look.length(token::SPACE_2)).child(labelled(press, Role::Button, words)).child(kbd("↵", look))
        });
        let first = place == 0;
        let block = div()
            .id(SharedString::from(format!("feature-more-open-{place}")))
            .w_full()
            .flex()
            .flex_col()
            .px(look.length(token::SPACE_3) + px(2.))
            .py(look.length(token::SPACE_3))
            .when(!first, |row| row.border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
            .bg(look.color(token::ACCENT).opacity(0.12))
            .child(text)
            .children(source);
        labelled(block, Role::Article, name).into_any_element()
    }

    /// The section on its own: the bar, Find, and the rows Find keeps in one card the width of the page.
    pub(super) fn render_more(&self, look: &Look, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let Some(more) = &self.more else { return div().into_any_element() };
        let section = more.section;
        let feature = match &self.page {
            Load::Read(page) => page.feature.title.clone(),
            _ => String::new(),
        };
        let pad = look.length(token::SPACE_6) + look.length(token::SPACE_1);
        let back = labelled(ghost_with(look, "feature-more-back", Some("arrow-left"), "Back", false).tooltip(tip("Back to the page")).on_click(cx.listener(|this, _, window, cx| this.close_more(window, cx))), Role::Button, "Back to the page");
        let place = format!("{feature} › {}", section.title());
        let crumb = labelled(
            div().id("feature-more-where").flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(place.clone())),
            Role::Heading,
            place,
        );
        let bar = div()
            .id("feature-more-bar")
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_3))
            .px(pad)
            .py(look.length(token::SPACE_3))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_RAISED))
            .child(div().flex_none().flex().items_center().gap(look.length(token::SPACE_2)).child(back).child(kbd("Esc", look)))
            .child(crumb);
        let typing = more.find.read(cx).focus_handle(cx).is_focused(window);
        let field = labelled(
            div().id("feature-more-find").flex_1().min_w_0().key_context(crate::keymap::TEXT_BOX).text_size(look.length(token::TEXT_XS)).child(Input::new(&more.find).appearance(false)),
            Role::SearchInput,
            format!("Find in {}", section.title()),
        );
        let find = div()
            .id("feature-more-find-box")
            .flex_none()
            .h(look.length(token::H_CONTROL_LG))
            .px(look.length(token::SPACE_2) + px(2.))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if typing { ring_colour(look) } else { look.color(token::BORDER_DEFAULT) })
            .bg(look.color(token::BG_BASE))
            .child(glyph("search", look.length(token::SPACE_3) + px(2.), look.color(token::FG_SUBTLE)))
            .child(field)
            .child(kbd("/", look));
        let on_rows = more.rows.is_focused(window);
        let body = self.cards.get(&section);
        let mut list = div().id(SharedString::from(format!("feature-more-rows-{}", section.id()))).track_focus(&more.rows).track_scroll(&more.scroll).flex_1().min_h_0().overflow_y_scroll().flex().flex_col();
        if let Some(body) = body {
            for (place, row) in more.shown.iter().copied().enumerate() {
                let picked = more.at == Some(place);
                if picked && more.open {
                    list = list.child(self.open_row(body, row, place, look, cx));
                    continue;
                }
                let spot = Spot { picked, first: place == 0, bug: false, divider: None };
                let Some((line, name)) = self.deep_row(section, body, row, SharedString::from(format!("feature-more-row-{}-{place}", section.id())), spot, look) else { continue };
                let line = line.on_click(cx.listener(move |this, _, window, cx| {
                    let again = this.more.as_ref().is_some_and(|more| more.at == Some(place));
                    if let Some(more) = &mut this.more {
                        more.at = Some(place);
                        more.open = again;
                    }
                    this.focus_more_rows(window, cx);
                }));
                list = list.child(labelled(line, Role::ListBoxOption, name));
            }
        }
        if more.shown.is_empty() {
            let said = "No row holds that.";
            list = list.child(labelled(div().id("feature-more-none").px(look.length(token::SPACE_3) + px(2.)).py(look.length(token::SPACE_3)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child(said), Role::Label, said));
        }
        let card = shell(look, SharedString::from(format!("feature-more-card-{}", section.id())), on_rows, false).flex_1().min_h_0().child(labelled(list, Role::ListBox, section.title()));
        let page = div().flex_1().min_h_0().flex().flex_col().gap(look.length(token::SPACE_3)).px(pad).pt(look.length(token::SPACE_4)).pb(look.length(token::SPACE_6)).child(find).child(card);
        labelled(div().id("feature-more").size_full().flex().flex_col().child(bar).child(page), Role::Region, section.title()).into_any_element()
    }
}
