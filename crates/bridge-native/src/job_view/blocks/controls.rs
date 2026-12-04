//! The reader's controls over a block document, on one slim row: the revision picker and the Contents menu at the left;
//! Find, the state where it is not Reading, Archive and Share at the right. The document's own title is its one title.

use gpui::{div, prelude::*, AnyElement, Context, Entity, KeyDownEvent, Role, SharedString, Window};
use gpui_component::input::Input;

use super::{BlockPage, Place};
use crate::dropdown::Entry;
use crate::job_view::reader::Reader;
use crate::job_view::rows::{glyph, tip, Size};
use crate::job_view::JobView;
use crate::labels::labelled;
use crate::look::{token, ActiveLook as _, Look};

/// The Contents menu's entries, by place: a menu entry's id lives as long as the app.
const SECTIONS: [&str; 40] = [
    "s0", "s1", "s2", "s3", "s4", "s5", "s6", "s7", "s8", "s9", "s10", "s11", "s12", "s13", "s14", "s15", "s16", "s17", "s18", "s19", "s20", "s21", "s22", "s23", "s24", "s25", "s26", "s27", "s28", "s29", "s30", "s31",
    "s32", "s33", "s34", "s35", "s36", "s37", "s38", "s39",
];

impl JobView {
    /// The block page a reader tab draws.
    pub(in crate::job_view) fn blocks_tab_page(&self, job: &str, page: &str) -> Option<Entity<BlockPage>> {
        self.block_pages.get(Place::Tab, job, page)
    }

    /// The controls row over a block document. `chip` is None while the state is Reading.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::job_view) fn blocks_controls(&self, id: &SharedString, name: &str, held: &Reader, picker: AnyElement, chip: Option<AnyElement>, away: Option<AnyElement>, shared: Option<AnyElement>, share: AnyElement, look: &Look, cx: &Context<Self>) -> AnyElement {
        let page = self.blocks_tab_page(id, &held.key);
        let contents = {
            let (job, name_c) = (id.clone(), name.to_string());
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-contents:{name}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .text_size(look.length(token::TEXT_XS))
                    .text_color(look.color(token::FG_MUTED))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                    .tooltip(tip("Go to a section, T"))
                    .child(glyph(look, "list", Size::Small, look.color(token::FG_SUBTLE)))
                    .child("Contents")
                    .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_SUBTLE)))
                    .on_click(cx.listener(move |this, _, window, cx| this.blocks_contents(&job, &name_c, false, window, cx))),
                Role::Button,
                "Contents",
            )
        };
        let find = page.as_ref().map(|page| self.blocks_find_box(page, look, cx));
        labelled(
            div()
                .id(SharedString::from(format!("reader-band:{name}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_2))
                .bg(look.color(token::BG_BASE))
                .border_b(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .child(picker)
                .child(contents)
                .child(div().flex_1())
                .children(find)
                .children(chip)
                .children(away)
                .children(shared)
                .child(share),
            Role::Toolbar,
            "Reader acts",
        )
        .into_any_element()
    }

    /// Find: a glyph that opens the box, or the open box with where the find stands beside it.
    fn blocks_find_box(&self, page: &Entity<BlockPage>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let held = page.read(cx);
        let name = held.page.clone();
        if !held.finding {
            let opens = page.clone();
            return labelled(
                crate::job_view::head::icon_frame(look, "blocks-find-open", "search", false, false)
                    .tooltip(tip("Find in the document, ⌘F"))
                    .on_click(cx.listener(move |_, _, window, cx| opens.update(cx, |page, cx| page.open_find(window, cx)))),
                Role::Button,
                "Find",
            )
            .into_any_element();
        }
        let said = held.find_said();
        let shuts = page.clone();
        div()
            .id(SharedString::from(format!("blocks-find:{name}")))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    shuts.update(cx, |page, cx| page.close_find(cx));
                    window.focus(&this.row_focus, cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .w(look.length(token::SPACE_12) * 4.)
                    .h(look.length(token::H_CONTROL))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_MD))
                    .bg(look.color(token::BG_RAISED))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(look.color(token::ACCENT))
                    .child(glyph(look, "search", Size::Small, look.color(token::FG_SUBTLE)))
                    .child(labelled(
                        div()
                            .id(SharedString::from(format!("blocks-find-box:{name}")))
                            .key_context(crate::keymap::TEXT_BOX)
                            .flex_1()
                            .min_w_0()
                            .text_size(look.length(token::TEXT_XS))
                            .child(Input::new(&held.search).appearance(false)),
                        Role::SearchInput,
                        "Find in the document",
                    )),
            )
            .children(said.map(|said| {
                labelled(
                    div().id(SharedString::from(format!("blocks-found:{name}"))).flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).whitespace_nowrap().child(SharedString::from(said.clone())),
                    Role::Status,
                    said,
                )
            }))
            .into_any_element()
    }

    /// The Contents menu: every section, the one the words are at marked; a pick goes to it.
    pub(in crate::job_view) fn blocks_contents(&mut self, id: &SharedString, name: &str, from_keys: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(held) = self.reader_of(id, name) else { return };
        let Some(page) = self.blocks_tab_page(id, &held.key) else { return };
        let (heads, on) = {
            let read = page.read(cx);
            let heads = read.heads();
            let on = read.on_head(&heads, &cx.look());
            (heads, on)
        };
        let entries: Vec<Entry> = heads.iter().zip(SECTIONS.iter()).map(|((key, words), slot)| Entry::Choice { id: slot, label: words.clone().into(), on: on.as_deref() == Some(key.as_str()) }).collect();
        if entries.is_empty() {
            return;
        }
        let at = crate::job_view::head::drawn(window, cx, Role::Button, "Contents").map_or_else(|| window.mouse_position(), crate::dropdown::under);
        let back = Some(self.row_focus.clone());
        self.open_button_menu_from(gpui::Anchor::TopLeft, "Contents", entries, at, from_keys, back, move |_, picked, _, cx| {
            let Some(at) = picked.strip_prefix('s').and_then(|at| at.parse::<usize>().ok()) else { return };
            if let Some((key, _)) = heads.get(at) {
                let key = key.clone();
                page.update(cx, |page, cx| page.go_to(&key, cx));
            }
        }, window, cx);
    }

    /// ⌘F in a block document's reader: the find box opens, or takes the keys again.
    pub(in crate::job_view) fn blocks_open_find(&mut self, page: &Entity<BlockPage>, window: &mut Window, cx: &mut Context<Self>) {
        page.update(cx, |page, cx| page.open_find(window, cx));
        cx.notify();
    }
}
