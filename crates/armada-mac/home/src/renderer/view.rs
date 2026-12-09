//! The Home and Sitting fixture screens use the app shell’s accessibility services.

use gpui::{canvas, div, img, prelude::*, relative, svg, AnimationExt, Context, Div, Hsla, MouseButton, Role, Window};

use crate::{Item, PageFolder};

use super::{Destination, HomeFixture, Place, BACK, OPEN};
use armada_mac_ui::{chartroom, navigation};

#[derive(Clone)]
struct BlockDrag(String);

#[derive(Clone)]
struct PlaceDrag(String);

struct BlockDragPreview {
    label: String,
    background: Hsla,
}

impl Render for BlockDragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().bg(self.background).child(self.label.clone())
    }
}

impl HomeFixture {
    fn title(&self, text: impl Into<gpui::SharedString>) -> Div {
        div().font_family("Voyage Label").font_weight(self.look.weight("title-weight"))
            .text_size(self.length("title-text")).line_height(self.length("title-line")).child(text.into())
    }

    fn quiet(&self, text: impl Into<gpui::SharedString>) -> Div {
        div().text_color(self.color("on-surface-variant")).text_size(self.length("small-text")).line_height(self.length("small-line"))
            .child(text.into())
    }

    fn card(&self, token: &str) -> Div {
        chartroom::card(&self.look, self.color(token))
    }

    pub(super) fn icon(&self, name: &str, tone: &str) -> gpui::Svg {
        svg().path(format!("icons/{name}.svg")).size(self.length("glyph-size"))
            .text_color(self.color(tone)).flex_none()
    }

    fn ordered_places(&self) -> Vec<(&str, &'static str)> {
        let glyphs = ["house", "sailboat", "git-pull-request", "inbox", "users", "clock",
            "files", "ship", "layers", "plug", "bug"];
        let mut places: Vec<_> = self.spec.fields.places.iter().map(String::as_str).zip(glyphs)
            .chain(self.workspace.then_some(("Files", "folder-open")))
            .chain(armada_mac_ui::workspace_page::Page::ALL.into_iter()
                .filter(|page| self.workspace && !matches!(page, armada_mac_ui::workspace_page::Page::Design | armada_mac_ui::workspace_page::Page::Plugins))
                .filter_map(|page| page.rail())).collect();
        places.sort_by_key(|(place, _)| self.layout.place_order().iter().position(|id| id == place).unwrap_or(usize::MAX));
        places
    }

    fn move_place_before(&mut self, source: &str, before: Option<&str>, cx: &mut Context<Self>) {
        if before == Some(source) {
            return;
        }
        let mut order: Vec<String> = self.ordered_places().into_iter().map(|(id, _)| id.to_owned()).collect();
        let Some(source_index) = order.iter().position(|id| id == source) else { return };
        let place = order.remove(source_index);
        let target_index = before.and_then(|target| order.iter().position(|id| id == target)).unwrap_or(order.len());
        order.insert(target_index, place);
        self.layout.set_place_order(order);
        self.save_layout();
        cx.notify();
    }

    fn nudge_place(&mut self, destination: Destination, direction: &str, cx: &mut Context<Self>) -> bool {
        let ordered: Vec<String> = self.ordered_places().into_iter().map(|(id, _)| id.to_owned()).collect();
        let Some(index) = ordered.iter().position(|id| Self::destination_for_place(id) == Some(destination)) else {
            return false;
        };
        let target = match direction {
            "up" if index > 0 => ordered.get(index - 1),
            "down" if index + 1 < ordered.len() => ordered.get(index + 2),
            _ => return false,
        };
        self.move_place_before(&ordered[index], target.map(String::as_str), cx);
        true
    }

    fn place_drop_gap(&self, before: Option<&str>, cx: &mut Context<Self>) -> impl IntoElement {
        let target = before.map(str::to_owned);
        let edge = self.color("primary");
        let hover_target = target.clone();
        div().id(format!("home.rail.insert.{}", before.unwrap_or("end")))
            .h(self.length("rail-place-gap")).flex_none()
            .drag_over(move |style, drag: &PlaceDrag, _, _| {
                if Some(drag.0.as_str()) == hover_target.as_deref() {
                    return style;
                }
                style.bg(edge)
            })
            .on_drop(cx.listener(move |this, drag: &PlaceDrag, _, cx| this.move_place_before(&drag.0, target.as_deref(), cx)))
    }

    fn rail(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = &self.spec.fields;
        let hairline = self.length("hairline");
        let focus_color = self.color("primary");
        let ordered = self.ordered_places();
        let places = ordered.iter().copied();
        let first_more = places.clone().nth(6).and_then(|(place, _)| Self::destination_for_place(place));
        div().w(self.rail_width - self.length("rail-splitter-width")).flex_none().flex().flex_col()
            .p(self.length("rail-padding")).pr(self.length("rail-padding") - self.length("rail-splitter-width") + self.length("hairline")).pb(self.length("rail-padding") - self.length("caption-gap"))
            .gap(self.length("rail-section-gap")).bg(self.color("surface-dim"))
            .child(div().flex().items_center().pr(self.length("rail-workspace-row-pad"))
                .child(div().flex_1().min_w_0().child(self.project_switcher(cx)))
                .child(self.rail_toggle(cx)))
            .child(self.find_button(window.modifiers().platform, cx))
            .child(div().id("home.rail-content").flex_1().min_h_0().flex().flex_col().overflow_y_scroll().track_scroll(&self.places_scroll)
                .gap(self.length("card-padding"))
                .child(div().flex().flex_col()
                .child(div().px(self.length("rail-workspace-inset")).pb(self.length("caption-gap") + self.length("rail-place-gap"))
                    .child(self.quiet(self.word("rail.places_heading"))
                        .text_size(self.length("label-text")).line_height(self.length("rail-heading-line"))
                        .font_weight(self.look.weight("title-weight"))))
                .children(places.clone().take(6).map(|(place, glyph)| {
                    div().when(!self.compact_navigation, |row| row.child(self.place_drop_gap(Some(place), cx)))
                        .child(self.place_row(place, glyph, cx))
                }))
                .when(self.more_places && !self.compact_navigation, |rail| {
                    let row_height = self.length("rail-workspace-row-pad") * 2.
                        + self.length("glyph-size").max(self.length("small-line"))
                        + self.length("rail-place-gap") + self.length("hairline") * 2.;
                    let reveal_height = row_height * places.clone().count().saturating_sub(6) as f32
                        + self.length("rail-place-gap");
                    let rows = div().pl(self.length("item-gap")).overflow_hidden().flex_none()
                        .children(places.clone().skip(6).map(|(place, glyph)| {
                            div().child(self.place_drop_gap(Some(place), cx)).child(self.place_row(place, glyph, cx))
                        })).child(self.place_drop_gap(None, cx));
                    if cx.reduce_motion() {
                        rail.child(rows)
                    } else {
                        let scroll = self.places_scroll.clone();
                        rail.child(rows.with_animation("home.rail.more-reveal",
                            gpui::Animation::new(self.look.duration("state-change")),
                            move |rows, progress| {
                                scroll.scroll_to_bottom();
                                rows.max_h(reveal_height * progress)
                            }))
                    }
                })
                .when(!self.compact_navigation, |list| list.pt(self.length("caption-gap")).child(armada_mac_ui::interaction::hover_feedback(&self.look, "home.rail.more", true,
                    self.label(div().id("home.rail.more").flex().items_center().justify_between()
                    .track_focus(&self.more_places_focus).tab_stop(true).aria_expanded(self.more_places)
                    .focus(move |style| style.border(hairline).border_color(focus_color))
                    .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                        if !this.more_places_focus.is_focused(window) {
                            return;
                        }
                        match event.keystroke.key.as_str() {
                            "enter" | "space" => {
                                this.more_places = !this.more_places;
                                if this.more_places {
                                    this.places_scroll.scroll_to_bottom();
                                }
                                cx.notify();
                            }
                            "down" if this.more_places => {
                                if let Some(first) = first_more.and_then(|destination| this.destination_focus.get(&destination)) {
                                    first.focus(window, cx);
                                }
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .px(self.length("item-gap")).py(self.length("nav-row-vertical")).cursor_pointer()
                    .child(div().flex().gap(self.length("item-gap")).items_center()
                        .child(self.icon("ellipsis", "on-surface-variant")).child(self.word("rail.more_places_count").replace("{count}", &places.clone().count().saturating_sub(6).to_string())))
                    .child(self.icon(if self.more_places { "chevron-up" } else { "chevron-down" }, "on-surface-variant"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.more_places = !this.more_places;
                        if this.more_places {
                            this.places_scroll.scroll_to_bottom();
                        }
                        cx.notify();
                    })), Role::Button, self.word("rail.more_places"))))))
            .when(self.compact_navigation, |rail| rail.child(self.compact_pages(&data.pages, cx)))
            .when(!self.compact_navigation, |rail| rail.child(self.pages(&data.pages, cx))))
            .child(self.rail_footer(cx))
    }

    fn rail_toggle(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_component::button::{Button, ButtonVariants};
        let label = self.word(if self.rail_collapsed { "rail.expand_sidebar" } else { "rail.collapse_sidebar" });
        self.label(div().id("rail.toggle-label").aria_expanded(!self.rail_collapsed)
            .child(Button::new("rail.toggle").ghost().p_0().size(self.length("rail-toggle-size"))
                .accessibility_label(label).child(self.icon("panel-right", "on-surface-variant"))
                .on_click(cx.listener(|this, _, _, cx| {
                    this.rail_collapsed = !this.rail_collapsed;
                    this.project_menu_open = false;
                    this.rail_footer.menu_open = false;
                    this.rail_drag = None;
                    cx.notify();
                }))), Role::Button, label)
    }

    fn project_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_component::button::{Button, ButtonVariants};
        let project = &self.spec.fields.project;
        let name = self.word("rail.project_switcher");
        let uses_picker = self.workspace;
        let content = div().w_full().flex().items_center().gap(self.length("rail-workspace-inset"))
            .child(img(self.flagship.clone()).size(self.length("header-padding")).rounded(self.length("item-radius")))
            .child(div().min_w_0().font_weight(self.look.weight("title-weight"))
                .child(div().font_family("Voyage Label").text_size(self.length("body-text"))
                    .line_height(self.length("rail-project-title-line")).truncate()
                    .child(if self.setup_navigation { self.word("window.title").to_owned() } else { project.clone() }))
                .child(self.quiet(self.spec.fields.context.clone()).text_size(self.length("label-text"))
                    .line_height(self.length("rail-project-context-line")).truncate()))
            .when(uses_picker, |header| header.child(self.icon("chevron-down", "on-surface-variant")));
        div().id("rail.project-switcher.area").relative()
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" && this.project_menu_open {
                    this.project_menu_open = false;
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(if uses_picker {
                self.label(div().id("rail.project-switcher.label")
                    .aria_expanded(self.project_menu_open)
                    .child(Button::new("rail.project-switcher").ghost().w_full().h(self.length("rail-project-height"))
                        .accessibility_label(name).child(content)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.project_menu_open = !this.project_menu_open;
                            cx.notify();
                        }))), Role::Button, name)
            } else {
                content.into_any_element()
            })
            .when(uses_picker && self.project_menu_open, |area| area.child(gpui::deferred(
                self.card("surface-container-high").id("rail.project-switcher.popup")
                    .absolute().top_full().w_full().occlude()
                    .on_mouse_down_out(cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                        let on_trigger = (this.host.bounds)(window, cx, Role::Button, name)
                            .is_some_and(|bounds| bounds.contains(&event.position));
                        if event.button == MouseButton::Left && !on_trigger {
                            this.project_menu_open = false;
                            cx.notify();
                        }
                    }))
                    .child(self.quiet(self.word("foundation.current_project")))
                    .child(Button::new("rail.project-switcher.current").ghost().label(project.clone())
                        .on_click(cx.listener(|this, _, _, cx| this.navigate(Destination::Home, cx))))
                    .child(Button::new("rail.project-switcher.projects").ghost().label(self.word("rail.manage_projects"))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.navigate(Destination::Foundation(armada_mac_ui::workspace_page::Page::Projects), cx);
                        })))
            )))
    }

    fn find_button(&self, command_held: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let label = self.word("rail.find");
        let focus = self.color("primary");
        let hairline = self.length("hairline");
        self.label(div().id("home.rail.find").track_focus(&self.find_focus).tab_stop(true)
            .border(hairline).border_color(self.color("outline-variant"))
            .focus(move |style| style.border_color(focus))
            .flex().items_center().justify_between().h(self.length("rail-find-height")).px(self.length("rail-workspace-inset")).cursor_pointer()
            .bg(self.color("surface-container-low")).rounded(self.length("item-radius"))
            .child(div().flex().items_center().gap(self.length("item-gap"))
                .child(self.icon("search", "on-surface-variant")).child(self.quiet(label)))
            .child(armada_mac_ui::navigation::key_hint(&self.look, "⌘K", command_held))
            .on_click(cx.listener(|_, _, _, cx| cx.emit(Destination::Find)))
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if this.find_focus.is_focused(window) && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                    cx.stop_propagation();
                    cx.emit(Destination::Find);
                }
            })), Role::Button, label)
    }

    fn rail_footer(&self, cx: &mut Context<Self>) -> Div {
        use crate::rail_footer::{self, Action, Appearance};
        rail_footer::render(
            Appearance {
                look: &self.look, width: self.rail_width, available: self.update_entry == Some(true),
                includes_fleet: self.update_includes_fleet, show_menu: self.workspace,
            },
            &self.rail_footer, |key| self.word(key), |element, role, name| self.label(element, role, name),
            self.host.bounds,
            |this| &mut this.rail_footer,
            |this, action, _, cx| this.navigate(match action {
                Action::ApplyUpdate => Destination::ApplyUpdate,
                Action::Updates => Destination::Updates,
                Action::Settings => Destination::Settings,
            }, cx),
            cx,
        )
    }

    fn rail_splitter(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let handle = armada_mac_ui::rail::splitter(&self.look, "home.rail.resize", &self.rail_focus, window, self.rail_drag.is_some(),
            cx.listener(|this, event: &gpui::MouseDownEvent, window, cx| {
                this.rail_focus.focus(window, cx);
                this.rail_drag = Some(armada_mac_ui::rail::Resize::new(event.position.x, this.rail_width));
                cx.notify();
            }),
            {
                let adjust = cx.listener(|this, adjustment: &armada_mac_ui::rail::Adjustment, window, cx| {
                    use armada_mac_ui::rail::Adjustment;
                    let width = match *adjustment {
                        Adjustment::Nudge(delta) => this.rail_width + delta,
                        Adjustment::Cancel => this.rail_drag.take().map_or(this.rail_width, |drag| drag.initial_width()),
                    };
                    this.set_rail_width(width, window.viewport_size().width, cx);
                    cx.notify();
                });
                move |delta, window, cx| adjust(&delta, window, cx)
            });

        self.label(handle, Role::Splitter, self.word("module.resize"))
    }

    fn destination_link(
        &self, row: Div, destination: Destination, label: &str, cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let focus = self.destination_focus.get(&destination).cloned();
        let ring = self.color("primary");
        let id = format!("workspace.rail.{destination:?}");
        let target = self.label(row.id(id.clone()).w_full().cursor_pointer()
            .when_some(focus, |row, focus| row.track_focus(&focus).tab_stop(true)
                .focus(|style| style.border(self.length("hairline")).border_color(ring))
                .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                    if !focus.is_focused(window) {
                        return;
                    }
                    let key = &event.keystroke;
                    if key.modifiers.alt && !this.compact_navigation && this.nudge_place(destination, &key.key, cx) {
                        cx.stop_propagation();
                    } else if matches!(key.key.as_str(), "enter" | "space") {
                        this.navigate(destination, cx);
                        cx.stop_propagation();
                    }
                })))
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(destination, cx))),
            Role::Button, label.to_owned());
        armada_mac_ui::interaction::hover_feedback(&self.look, id, true, target)
    }

    fn destination_for_place(place: &str) -> Option<Destination> {
        match place {
            "Home" => Some(Destination::Home),
            "Voyages" => Some(Destination::Voyages),
            "Inbox" => Some(Destination::Inbox),
            "Pull requests" => Some(Destination::PullRequests),
            "Artifacts" => Some(Destination::Artifacts),
            "Files" => Some(Destination::Files),
            "Skiffs" => Some(Destination::Skiffs),
            "Debug" => Some(Destination::Debug),
            "Crew" => Some(Destination::Crew),
            "Settings" => Some(Destination::Settings),
            "Sittings" => Some(Destination::Sitting),
            _ => armada_mac_ui::workspace_page::Page::ALL.into_iter()
                .find(|page| page.rail().is_some_and(|(label, _)| label == place))
                .map(Destination::Foundation),
        }
    }

    fn place_row(&self, place: &str, glyph: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let destination = Self::destination_for_place(place);
        let label = match destination {
            Some(Destination::Foundation(page)) => self.word(page.title_key()),
            _ => place,
        };
        let active = if self.setup_navigation { place == "Home" }
            else if self.workspace { destination.is_some() && destination == self.workspace_destination }
            else { place == "Home" && self.place() == Place::Home };
        let row = div().flex().items_center().gap(self.length("rail-workspace-inset")).px(self.length("rail-workspace-inset"))
            .py(self.length("rail-workspace-row-pad")).rounded(self.length("item-radius"))
            .border(self.length("hairline")).border_color(self.color("surface-dim").opacity(0.))
            .when(active, |row| row.bg(self.color("surface-container")).border_color(self.color("outline-variant")))
            .child(self.icon(glyph, if active { "primary" } else { "on-surface-variant" }))
            .child(self.quiet(label.to_owned()).font_weight(self.look.weight("title-weight"))
                .text_color(self.color(if active { "on-surface" } else { "on-surface-variant" })))
            .when_some(match place { "Pull requests" if !self.workspace || self.compact_navigation => Some("8"), "Inbox" if !self.workspace || self.compact_navigation => Some("3"), _ => None }, |row, count| {
                row.child(div().flex_1()).child(self.quiet(count).px(self.length("caption-gap"))
                    .rounded(self.length("pill-radius")).bg(self.color("primary-container")).text_color(self.color("primary")))
            });
        if let Some(destination) = destination.filter(|_| self.workspace) {
            let link = self.destination_link(row, destination, label, cx);
            if self.compact_navigation {
                return link;
            }
            let label = label.to_owned();
            let background = self.color("panel");
            let view = cx.entity().downgrade();
            div().id(format!("home.rail.drag.{place}")).child(link)
                .on_drag(PlaceDrag(place.to_owned()), move |_, _, _, cx| {
                    let _ = view.update(cx, |this, cx| {
                        this.dragged_block.take();
                        cx.notify();
                    });
                    cx.new(|_| BlockDragPreview { label: label.clone(), background })
                }).into_any_element()
        } else {
            row.into_any_element()
        }
    }

    fn create_page_button(&self, cx: &mut Context<Self>) -> impl IntoElement {
        use gpui_component::button::{Button, ButtonVariants};
        let label = self.word("workspace_pages.create");
        self.label(div().id("rail.pages.create-label")
            .child(Button::new("rail.pages.create").ghost().p_0()
                .size(self.length("card-padding")).accessibility_label(label)
                .child(self.icon("plus", "on-surface-variant"))
                .on_click(cx.listener(|this, _, _, cx| this.navigate(Destination::CreatePage, cx)))),
            Role::Button, label)
    }

    fn compact_pages(&self, folders: &[PageFolder], cx: &mut Context<Self>) -> Div {
        let pages = folders.iter().flat_map(|folder| &folder.children);
        let count = pages.clone().count();
        div().flex().flex_col().gap(self.length("caption-gap"))
            .border_t(self.length("hairline")).border_color(self.color("outline-variant"))
            .pt(self.length("item-gap"))
            .child(div().px(self.length("rail-workspace-inset")).flex().items_center().justify_between()
                .child(self.quiet(format!("{} {count}", self.word("kickoff.pages"))))
                .child(self.create_page_button(cx)))
            .children(pages.filter(|page| page.route == crate::PageId::OfflineRecovery).map(|page| {
                self.destination_link(div().flex().items_center().gap(self.length("item-gap"))
                    .px(self.length("rail-workspace-inset")).py(self.length("caption-gap"))
                    .child(self.icon(&page.icon, "on-surface-variant")).child(self.quiet(page.name.clone())),
                    Destination::Page(page.route), &page.name, cx)
            }))
    }

    fn pages(&self, folders: &[PageFolder], cx: &mut Context<Self>) -> Div {
        use gpui_component::input::{Input, InputEvent, InputState};
        let tone = "on-surface-variant";
        let query = self.pages_filter.as_ref().map_or_else(String::new, |input| input.read(cx).value().to_lowercase());
        let filter = self.label(div().id("home.pages.filter").cursor_pointer()
            .child(self.icon("search", tone))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.pages_filter.take().is_none() {
                    let input = cx.new(|cx| InputState::new(window, cx).placeholder(this.word("rail.filter_pages")));
                    cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    }).detach();
                    gpui::Focusable::focus_handle(input.read(cx), cx).focus(window, cx);
                    this.pages_filter = Some(input);
                }
                cx.notify();
            })), Role::Button, self.word("rail.filter_pages"));
        let filter = armada_mac_ui::interaction::hover_feedback(&self.look, "home.pages.filter", true, filter);
        let mut list = div().id("home.pages.tree").flex().flex_col().gap(self.length("caption-gap"))
            .max_h(self.length("pages-max-height")).overflow_y_scroll();
        for folder in folders {
            let matches = folder.name.to_lowercase().contains(&query);
            let children = folder.children.iter().filter(|page| matches || page.name.to_lowercase().contains(&query));
            if !matches && children.clone().next().is_none() {
                continue;
            }
            let expanded = !query.is_empty() || !self.closed_folders.contains(&folder.name);
            let name = folder.name.clone();
            let row = self.label(div().id(name.clone()).flex().items_center().justify_between()
                .px(self.length("item-radius")).py(self.length("nav-row-vertical")).cursor_pointer()
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon(if expanded { "folder-open" } else { "folder" }, tone))
                    .child(self.quiet(name.clone())))
                .child(self.icon(if expanded { "chevron-down" } else { "chevron-right" }, tone))
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.closed_folders.remove(&name) {
                        this.closed_folders.insert(name.clone());
                    }
                    cx.notify();
                })), Role::Button, folder.name.clone());
            list = list.child(armada_mac_ui::interaction::hover_feedback(&self.look,
                format!("page-folder:{}", folder.name), true, row));
            if expanded {
                list = list.children(children.map(|page| {
                    let destination = Destination::Page(page.route);
                    let row = div().flex().items_center().gap(self.length("item-gap"))
                        .pl(self.length("page-indent")).py(self.length("caption-gap"))
                        .when(self.workspace_destination == Some(destination), |row| row.bg(self.color("panel")))
                        .child(self.icon(&page.icon, tone).size(self.length("page-glyph-size")))
                        .child(self.quiet(page.name.clone()));
                    if self.workspace {
                        self.destination_link(row, destination, &page.name, cx)
                    } else {
                        row.into_any_element()
                    }
                }));
            }
        }
        div().flex().flex_col().gap(self.length("caption-gap"))
            .child(div().flex().items_center().justify_between().px(self.length("item-gap"))
                .child(self.quiet(self.word("rail.pages_heading")).text_size(self.length("label-text")))
                .child(div().flex().items_center().gap(self.length("item-gap")).child(filter)
                    .when(self.workspace, |actions| actions.child(self.create_page_button(cx)))))
            .children(self.pages_filter.as_ref().map(Input::new)).child(list)
    }

    fn header(&self, name: &str, cx: &mut Context<Self>) -> impl IntoElement {
        let data = &self.spec.fields;
        div().flex().items_end().justify_between()
            .px(self.length("shell-padding")).pt(self.length("header-padding")).pb(self.length("header-bottom"))
            .bg(self.color("surface")).border_b(self.length("hairline")).border_color(self.color("outline-variant"))
            .child(div().flex().flex_col().gap(self.length("caption-gap"))
                .child(self.quiet(data.day.to_uppercase()).text_color(self.color("secondary"))
                    .text_size(self.length("date-text")).line_height(self.length("date-line")))
                .child(self.label(self.title(self.heading(name)).id("home-fixture-heading")
                    .text_size(self.length("display-text")).line_height(self.length("display-line")), Role::Heading, self.heading(name)))
                .child(self.quiet(data.summary.clone()).text_size(self.length("body-text")).line_height(self.length("body-line"))))
            .child(div().flex().items_center().gap(self.length("item-gap"))
                .children(data.budget.harnesses.iter().max_by_key(|budget| budget.used_percent)
                    .map(|budget| div().flex().gap(self.length("item-gap")).items_center().p(self.length("item-gap"))
                        .bg(self.color("panel")).rounded(self.length("item-radius"))
                        .child(self.quiet(self.word("home_blocks.budget")))
                        .child(self.quiet(budget.name.clone()))
                        .child(self.budget_meter(budget.fraction(), "compact-meter-height").w(self.length("compact-meter-width")))
                        .child(self.quiet(format!("{}%", budget.used_percent.min(100))))))
                .when(name == "home.title" && !self.layout.hidden("fixture.home.sitting"), |bar| {
                    let button = gpui_component::button::Button::new("home.header-sitting")
                        .label(self.heading(OPEN)).bg(self.color("action")).text_color(self.color("on-primary"))
                        .on_click(cx.listener(|this, _, window, cx| this.activate(window, cx)));
                    bar.child(armada_mac_ui::interaction::hover_feedback(&self.look, "home.header-sitting", true, button))
                }))
    }

    fn posts(&self) -> Div {
        let data = &self.spec.fields;
        self.card("panel")
            .child(div().flex().items_center().justify_between()
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon("anchor", "secondary"))
                    .child(self.label(self.title(self.block_title("fixture.home.posts")).id("home.posts"), Role::Heading, self.block_title("fixture.home.posts"))))
                .child(self.quiet(data.posts_summary.clone())))
            .child(div().flex().gap(self.length("rail-padding"))
                .children(data.posts.iter().map(|post| {
                    let tone = match post.state.as_str() {
                        "Working" => "secondary",
                        "Reviewing" => "warning",
                        "Available" => "success",
                        _ => "on-surface-variant",
                    };
                    div().flex_1().min_w_0().flex().items_center().gap(self.length("item-gap"))
                        .p(self.length("item-gap")).rounded(self.length("post-radius"))
                        .border(self.length("hairline")).border_color(self.color("post-outline"))
                        .bg(self.color("surface-container-low"))
                        .children(self.avatars.get(post.avatar.as_str()).cloned().map(|avatar| {
                            div().size(self.length("header-padding")).flex_shrink_0().rounded(self.length("pill-radius"))
                                .border(self.length("hairline")).border_color(self.color(tone))
                                .bg(self.color("surface-container")).overflow_hidden()
                                .child(img(avatar).size_full())
                        }))
                        .child(div().min_w_0().flex().flex_col()
                            .child(self.title(post.name.clone()).truncate().text_size(self.length("body-text")).line_height(self.length("body-line")))
                            .child(self.quiet(post.state.clone()).text_size(self.length("label-text")).line_height(self.length("date-line"))
                                .text_color(self.color(tone))))
                })))
    }

    fn item(&self, item: &Item) -> Div {
        div().flex().items_center().justify_between().py(self.length("rail-padding"))
            .border_b(self.length("hairline")).border_color(self.color("outline-variant"))
            .child(div().child(self.title(item.title.clone())).child(self.quiet(item.detail.clone())))
            .child(self.icon("chevron-right", "on-surface-variant"))
    }

    fn action(&self, id: &'static str, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let caption = self.heading(id);
        let hover = self.color("primary-hover");
        let pressed = self.color("primary-pressed");
        let target = self.label(
            div().id(id).track_focus(&self.action).tab_stop(true)
                .cursor_pointer().hover(move |style| style.bg(hover)).active(move |style| style.bg(pressed))
                .when(id == OPEN, |target| target.text_color(self.color("primary")))
                .when(id != OPEN, |target| target.bg(self.color("action")).text_color(self.color("on-primary")))
                .border(self.length("focus-width"))
                .border_color(if self.action.is_focused(window) { self.color(if id == OPEN { "primary" } else { "on-primary" }) } else { gpui::Hsla::default() })
                .px(self.length("action-padding")).py(self.length("item-gap")).rounded(self.length("item-radius"))
                .child(caption.clone()).on_click(cx.listener(|this, _, window, cx| this.activate(window, cx))),
            Role::Button, caption,
        );
        armada_mac_ui::interaction::hover_feedback(&self.look, id, true, target)
    }

    fn next_sitting(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let sitting = &self.spec.fields.next_sitting;
        let waiting = sitting.items.iter().map(|item| item.title.as_str()).collect::<Vec<_>>().join(", ");
        self.card("panel")
            .child(div().flex().items_center().justify_between()
                .child(self.label(self.title(self.block_title("fixture.home.sitting")).id("home.next-sitting"),
                    Role::Heading, self.block_title("fixture.home.sitting")))
                .child(self.quiet(sitting.waiting.clone()).text_color(self.color("primary"))))
            .child(self.summary_card()
                .child(self.title(self.word("home_blocks.decisions")))
                .child(self.quiet(waiting)))
            .child(div().flex().justify_end().pt(self.length("item-gap"))
                .border_t(self.length("hairline")).border_color(self.color("outline-variant"))
                .child(self.action(OPEN, window, cx)))
    }

    fn summary_card(&self) -> Div {
        self.card("surface-container-low").p(self.length("action-padding")).gap(self.length("caption-gap"))
    }

    fn status(&self, label: &str, tone: &str, fill: &str) -> Div {
        div().flex().items_center().gap(self.length("caption-gap")).px(self.length("item-gap"))
            .rounded(self.length("pill-radius")).bg(self.color(fill))
            .child(div().size(self.length("status-dot")).rounded(self.length("pill-radius")).bg(self.color(tone)))
            .child(self.quiet(label.to_owned()).text_color(self.color(tone)))
    }

    fn progress(&self, cx: &mut Context<Self>) -> Div {
        self.card("panel")
            .child(div().flex().items_center().justify_between()
                .child(self.title(self.block_title("fixture.home.progress")))
                .when(self.workspace, |row| row.child(gpui_component::button::Button::new("home.view-voyages")
                    .label(self.word("home_blocks.view_voyages"))
                    .on_click(cx.listener(|this, _, _, cx| this.navigate(Destination::Voyages, cx))))))
            .child(self.voyage_summary("Offline recovery", "First mate · Alignment ready", "Needs decision", "warning", "primary-container"))
            .child(self.voyage_summary(&self.spec.fields.progress.title, &self.spec.fields.progress.detail, "Building", "success", "success-container"))
    }

    fn voyage_summary(&self, title: &str, detail: &str, status: &str, tone: &str, fill: &str) -> Div {
        self.summary_card().flex_row().items_center().justify_between()
            .child(div().child(self.title(title.to_owned())).child(self.quiet(detail.to_owned())))
            .child(self.status(status, tone, fill))
    }

    fn budget_meter(&self, fraction: f32, height: &str) -> Div {
        div().h(self.length(height)).overflow_hidden().rounded(self.length("pill-radius"))
            .bg(self.color("surface-container-highest"))
            .child(div().w(relative(fraction)).h_full().bg(self.color("primary")))
    }

    fn budget(&self) -> Div {
        self.card("panel").child(self.title(self.block_title("fixture.home.budget")))
            .children(self.spec.fields.budget.harnesses.iter().map(|budget| {
                div().flex().flex_col().gap(self.length("caption-gap"))
                    .child(div().flex().justify_between()
                        .child(self.quiet(budget.name.clone()))
                        .child(self.quiet(format!("{}%", budget.used_percent.min(100)))))
                    .child(self.budget_meter(budget.fraction(), "budget-meter"))
                    .child(self.quiet(self.word("home_blocks.budget_reset").replace("{reset}", &budget.reset)))
            }))
    }

    fn block(&self, id: &str, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (label, content) = match id {
            "fixture.home.posts" => (self.block_title("fixture.home.posts"), self.posts()),
            "fixture.home.sitting" => (self.block_title("fixture.home.sitting"), self.next_sitting(window, cx)),
            "fixture.home.progress" => (self.block_title("fixture.home.progress"), self.progress(cx)),
            "fixture.home.budget" => (self.block_title("fixture.home.budget"), self.budget()),
            _ => return None,
        };
        let drag_label = format!("{} {label}", self.word("home_blocks.move"));
        let background = self.color("surface-container-high");
        let group = id.to_owned();
        let view = cx.entity().downgrade();
        let handle = self.label(
            div().id("move").absolute().left(-self.length("grid-gap")).top_0()
                .w(self.length("grid-gap")).h(self.length("grid-gap")).flex().items_center().justify_center()
                .cursor_grab().opacity(0.).hover(|style| style.opacity(1.)).group_hover(group.clone(), |style| style.opacity(1.))
                .child(self.icon("grip-vertical", "on-surface-variant"))
                .on_drag(BlockDrag(id.to_owned()), move |drag, _, _, cx| {
                    cx.stop_propagation();
                    let _ = view.update(cx, |this, cx| {
                        this.dragged_block = Some(drag.0.clone());
                        cx.notify();
                    });
                    cx.new(|_| BlockDragPreview { label: label.clone(), background })
                }),
            Role::Button, drag_label,
        );
        let block_id = id.to_owned();
        let selection = self.inspector.as_ref().filter(|inspector| inspector.id == id);
        let height = self.layout.height(id).map(gpui::px);
        let size = std::rc::Rc::new(std::cell::Cell::new(gpui::Size::default()));
        let editor = self.block_resize_handle(id, group.clone(), size.clone(), cx);
        Some(self.label(div().id(id.to_owned()).group(group).relative().min_w_0()
            .child(div().id("body").when_some(height, |body, height| body.h(height).overflow_y_scroll())
                .child(content.when_some(height, |content, height| content.min_h(height))
                    .when_some(self.layout.surface(id), |content, token| content.bg(self.color(match token {
                        "primary" => "primary-container", "secondary" => "secondary-container",
                        "warning" => "warning-container", "error" => "error-container", token => token,
                    })))))
            .when_some(selection, |block, selection| block
                .rounded(self.length("item-radius"))
                .border(self.length("focus-width")).border_color(self.color("primary"))
                .child(div().absolute().top_0().left(self.length("rail-padding"))
                    .mt(-self.length("nav-row-vertical")).px(self.length("caption-gap"))
                    .rounded(self.length("caption-gap")).bg(self.color("primary"))
                    .text_color(self.color("on-primary")).font_family("Fragment Mono")
                    .text_size(self.length("label-text"))
                    .child(format!("{id} · {}", self.word(selection.size)))))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, window, cx| {
                this.inspect(block_id.clone(), window, cx);
                cx.stop_propagation();
            }))
            .child(canvas(move |bounds, _, _| size.set(bounds.size), |_, _, _, _| {}).absolute().size_full())
            .child(handle).child(editor), Role::Group, self.block_title(id)))
    }

    fn drop_gap(&self, index: usize, vertical: bool, available: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let tint = self.color("sitting-tint");
        let amber = self.color("primary");
        let subdued = self.color("sitting-border");
        let space = self.length("grid-gap");
        let gap = div().id(("home.drop-gap", index)).flex_none().rounded(self.length("post-radius"))
            .when(vertical, |gap| gap.w(space))
            .when(!vertical, |gap| gap.h(space).w_full())
            .when(available, |gap| gap.bg(tint).border(self.length("hairline")).border_color(subdued)
                .drag_over(move |style, _: &BlockDrag, _, _| style.bg(amber).border_color(amber))
                .on_drop(cx.listener(move |this, drag: &BlockDrag, _, cx| {
                    this.dragged_block.take();
                    this.move_block(&drag.0, index);
                    cx.notify();
                })));
        let label = self.word("home_blocks.drop").replace("{position}", &(index + 1).to_string());
        self.label(gap, Role::Group, label)
    }

    fn overview(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let children = self.layout.order();
        let source = self.dragged_block.as_ref().and_then(|id| children.iter().position(|child| child == id));
        let dragging = cx.has_active_drag() && source.is_some();
        let valid = |gap| dragging && source.is_some_and(|source| gap != source && gap != source + 1);
        let mut visible = children.iter().enumerate().filter(|(_, id)| !self.layout.hidden(id));
        let top = visible.next();
        let left = visible.next();
        let right = visible.collect::<Vec<_>>();
        let top_gap = top.map_or(children.len(), |(index, _)| index);
        let row_gap = left.map_or(children.len(), |(index, _)| index);
        let column_gap = right.first().map_or(children.len(), |(index, _)| *index);
        let end_gap = children.len();
        let top = top.and_then(|(_, id)| {
            Some(div().when_some(self.layout.width(id), |card, width| card.w(gpui::px(width)).max_w_full())
                .child(self.block(id, window, cx)?))
        });
        let left_width = left.and_then(|(_, id)| self.layout.width(id)).map(gpui::px);
        let left = left.and_then(|(_, id)| self.block(id, window, cx));
        let right = right.into_iter().enumerate().filter_map(|(row, (index, id))| {
            let block = self.block(id, window, cx)?;
            Some(div().when(row > 0, |column| {
                if dragging {
                    column.child(self.drop_gap(index, false, valid(index), cx))
                } else {
                    column.pt(self.length("card-padding"))
                }
            })
                .child(div().when_some(self.layout.width(id), |card, width| card.w(gpui::px(width)).max_w_full())
                    .child(block)))
        }).collect::<Vec<_>>();
        let hidden = children.iter().filter(|id| self.layout.hidden(id)).map(|id| {
            let block = id.clone();
            gpui_component::button::Button::new(format!("home.hidden.{block}"))
                .label(self.block_title(id)).on_click(cx.listener(move |this, _, window, cx| {
                    this.inspect(block.clone(), window, cx);
                }))
        }).collect::<Vec<_>>();
        div().flex().flex_col().px(self.length("shell-padding")).pb(self.length("shell-padding"))
            .child(self.drop_gap(top_gap, false, valid(top_gap), cx))
            .children(top)
            .child(self.drop_gap(row_gap, false, valid(row_gap), cx))
            .child(div().flex().items_stretch()
                .child(div().w(relative(0.58)).min_w_0().when_some(left_width, |column, width| {
                    column.w(width).max_w(relative(0.76))
                }).children(left))
                .child(self.drop_gap(column_gap, true, valid(column_gap), cx))
                .child(div().flex_1().min_w_0().flex().flex_col().children(right)))
            .child(self.drop_gap(end_gap, false, valid(end_gap), cx))
            .when(!hidden.is_empty(), |page| page.child(div().flex().flex_wrap().items_center().gap(self.length("item-gap"))
                .child(self.quiet(self.word("home_blocks.hidden_blocks"))).children(hidden)))
            .child(self.block_picker_prompt(cx))
    }

}

impl Render for HomeFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.rail_only() { None } else { Some(match self.place() {
            Place::Home => div().child(self.header("home.title", cx)).child(self.overview(window, cx)),
            Place::Sitting => div().child(self.header("sitting.title", cx))
                .child(div().p(self.length("shell-padding")).child(self.card("panel")
                    .child(self.title("Voyages for this Sitting"))
                    .children(self.spec.fields.next_sitting.items.iter().map(|item| self.item(item)))
                    .child(div().flex().child(self.action(BACK, window, cx))))),
        }) };
        let root = div().id("home-fixture").h_full().flex()
            .when(self.rail_only(), |root| root.w(self.rail_width()).flex_none())
            .when(!self.rail_only(), |root| root.size_full())
            .track_focus(&self.focus)
            .font_family("Maritime Body").text_size(self.length("body-text")).line_height(self.length("body-line"))
            .bg(self.color("background")).text_color(self.color("on-surface"))
            .key_context(navigation::CONTEXT)
            .when(!self.workspace, |scope| scope
                .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
                .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx))))
            .capture_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && cx.has_active_drag() && this.dragged_block.take().is_some() {
                    cx.stop_active_drag(window);
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(Self::keyboard))
            .on_modifiers_changed(cx.listener(|_, _: &gpui::ModifiersChangedEvent, _, cx| cx.notify()))
            .relative()
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if event.pressed_button == Some(MouseButton::Left) {
                    this.drag_block_size(event.position, cx);
                } else if this.block_resize.is_some() {
                    this.finish_resize(cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.finish_resize(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.finish_resize(cx)))
            .when(self.rail_collapsed, |root| root.child(div().flex_none().h_full()
                .p(self.length("rail-padding")).bg(self.color("surface-dim")).child(self.rail_toggle(cx))))
            .when(!self.rail_collapsed, |root| root.child(self.rail(window, cx)).child(self.rail_splitter(window, cx)))
            .child(armada_mac_ui::rail::track(self.rail_drag.is_some(),
                cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                    if let Some(drag) = this.rail_drag {
                        if event.pressed_button == Some(MouseButton::Left) {
                            let width = drag.width(event.position.x, window.viewport_size().width, &this.look);
                            if width != this.rail_width {
                                this.rail_width = width;
                                cx.notify();
                            }
                        } else {
                            this.finish_resize(cx);
                        }
                    }
                }),
                cx.listener(|this, _, _, cx| {
                    if this.rail_drag.is_some() {
                        this.finish_resize(cx);
                    }
                }),
            ))
            .children(content.map(|content| div().id("home-workspace").flex_1().min_w_0().overflow_y_scroll()
                .track_scroll(&self.home_scroll).child(content)))
            .children(self.block_picker(cx).filter(|_| !self.rail_only()).map(|panel| {
                div().absolute().bottom(self.length("header-padding")).right(self.length("shell-padding"))
                    .w(self.length("rail-max-width")).child(panel)
            }))
            .children(self.inspector_panel(cx).filter(|_| self.place() == Place::Home && !self.rail_only()).map(|panel| {
                div().absolute().top(self.length("header-padding")).right(self.length("shell-padding"))
                    .w(self.length("inspector-width").min(window.viewport_size().width - self.length("shell-padding") * 2.)).child(panel)
            })).into_any_element();
        if self.workspace { root } else { (self.host.root)(root) }
    }
}
