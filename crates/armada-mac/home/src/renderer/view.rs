//! The Home and Sitting fixture screens use the app shell’s accessibility services.

use gpui::{div, img, prelude::*, relative, svg, Context, Div, Hsla, MouseButton, Role, Window};

use crate::{Item, PageFolder};

use super::{Destination, HomeFixture, Place, BACK, OPEN};
use armada_mac_ui::{chartroom, navigation};

#[derive(Clone)]
struct BlockDrag(String);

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

    fn rail(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let data = &self.spec.fields;
        let glyphs = ["house", "sailboat", "git-pull-request", "inbox", "users", "calendar",
            "files", "ship", "layers", "plug", "bug"];
        let places = data.places.iter().map(String::as_str).zip(glyphs)
            .chain(self.workspace.then_some(("Files", "folder-open")));
        div().w(self.rail_width).flex_none().flex().flex_col()
            .p(self.length("rail-padding")).gap(self.length("card-padding")).bg(self.color("surface-dim"))
            .border_r(self.length("hairline")).border_color(self.color("outline-variant"))
            .child(div().flex().items_center().gap(self.length("item-gap"))
                .child(img(self.flagship.clone()).size(self.length("header-padding")).rounded(self.length("item-radius")))
                .child(div().child(self.title(data.project.clone())).child(self.quiet(data.context.clone()))))
            .child(div().flex().items_center().justify_between().p(self.length("item-gap"))
                .bg(self.color("surface-container-low")).rounded(self.length("item-radius"))
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon("search", "on-surface-variant")).child(self.quiet("Find")))
                .child(self.quiet("⌘K")))
            .child(div().flex().flex_col().gap(self.length("caption-gap"))
                .child(div().flex().justify_between().child(self.quiet("PLACES")).child(self.quiet("Edit")))
                .children(places.clone().take(6).map(|(place, glyph)| self.place_row(place, glyph, cx)))
                .child(armada_mac_ui::interaction::hover_feedback(&self.look, "home.rail.more", true,
                    self.label(div().id("home.rail.more").flex().items_center().justify_between()
                    .px(self.length("item-gap")).py(self.length("nav-row-vertical")).cursor_pointer()
                    .child(div().flex().gap(self.length("item-gap")).items_center()
                        .child(self.icon("ellipsis", "on-surface-variant")).child(format!("More ({})", places.clone().count().saturating_sub(6))))
                    .child(self.icon(if self.more_places { "chevron-up" } else { "chevron-down" }, "on-surface-variant"))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.more_places = !this.more_places;
                        cx.notify();
                    })), Role::Button, "More places")))
                .when(self.more_places, |rail| rail.child(div().pl(self.length("item-gap"))
                    .children(places.skip(6).map(|(place, glyph)| self.place_row(place, glyph, cx))))))
            .child(self.pages(&data.pages, cx))
            .child(div().flex_1())
            .child(self.rail_footer(cx))
    }

    fn rail_footer(&self, cx: &mut Context<Self>) -> Div {
        use gpui_component::{button::{Button, ButtonVariants}, Disableable};
        let available = self.update_entry == Some(true);
        let footer = div().flex().flex_col().gap(self.length("nav-row-vertical"))
            .border_t(self.length("hairline")).border_color(self.color("outline-variant"))
            .pt(self.length("item-gap"));
        let banner = || {
            let update = Button::new("rail.update-now").primary().w_full()
                .h(self.length("rail-update-action")).px(self.length("item-gap"))
                .accessibility_label(self.word("preview_update.update_now"))
                .child(div().text_size(self.length("label-text")).font_weight(self.look.weight("title-weight"))
                    .child(self.word("preview_update.update_now")))
                .bg(self.color("primary")).text_color(self.color("on-primary"))
                .on_click(cx.listener(|this, _, _, cx| this.navigate(Destination::ApplyUpdate, cx)));
            let details = Button::new("rail.update-details").w_full().h(self.length("rail-update-action"))
                .px(self.length("item-gap")).accessibility_label(self.word("preview_update.details"))
                .child(div().text_size(self.length("label-text")).font_weight(self.look.weight("title-weight"))
                    .child(self.word("preview_update.details")))
                .on_click(cx.listener(|this, _, _, cx| this.navigate(Destination::Updates, cx)));
            armada_mac_ui::chartroom::ready_update_card(&self.look, self.rail_width < self.length("rail-update-stack"),
                self.word("home_blocks.restart"), self.word(if self.update_includes_fleet {
                    "home_blocks.restart_detail"
                } else {
                    "preview_update.rail_detail"
                }), update, self.label(div().id("rail.details").child(details),
                    Role::Button, self.word("preview_update.details")))
        };
        let status = div().id("rail.main-status").relative().flex().items_center().gap(self.length("item-radius"))
            .px(self.length("item-radius")).py(self.length("nav-row-vertical")).rounded(self.length("item-radius"))
            .when(self.workspace, |row| row.track_focus(&self.main_status_focus).tab_stop(true)
                .focus(|style| style.bg(self.color("surface-container-high")))
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, _, cx| {
                    match event.keystroke.key.as_str() {
                        "enter" | "space" => this.main_status_open = !this.main_status_open,
                        "escape" if this.main_status_open => this.main_status_open = false,
                        _ => return,
                    }
                    cx.stop_propagation();
                    cx.notify();
                }))
                .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                    if this.main_status_open {
                        this.main_status_open = false;
                        cx.notify();
                    }
                })))
            .hover(|style| style.bg(self.color("surface-container-low")))
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                this.main_status_hovered = *hovered;
                cx.notify();
            }))
            .child(div().w(self.length("card-padding")).flex().justify_center()
                .child(div().size(self.length("status-dot")).rounded(self.length("pill-radius")).bg(self.color("success"))))
            .child(self.quiet(self.word("home_blocks.healthy")).flex_1().text_size(self.length("label-text"))
                .text_color(self.color("success")))
            .when(self.workspace, |row| row.child(self.quiet(self.word("rail.main_revision"))
                .font_family("Fragment Mono").text_size(self.length("label-text"))))
            .when(self.workspace && (self.main_status_hovered || self.main_status_open), |row| row.child(
                gpui::deferred(div().absolute().bottom_full().left_0().w(self.length("rail-status-tooltip"))
                    .p(self.length("rail-padding")).flex().flex_col().gap(self.length("nav-row-vertical"))
                    .bg(self.color("surface-container-high")).border(self.length("hairline"))
                    .border_color(self.color("outline-variant")).rounded(self.length("item-radius"))
                    .child(div().flex().justify_between().font_family("Fragment Mono").text_size(self.length("label-text"))
                        .child(div().text_color(self.color("success")).child(self.word("rail.main_last_merged")))
                        .child(self.quiet(self.word("rail.main_when")).font_family("Fragment Mono").text_size(self.length("label-text"))))
                    .child(div().font_weight(self.look.weight("title-weight")).child(self.word("rail.main_change")))
                    .child(self.quiet(self.word("rail.main_checks"))))));
        let status = self.label(status, Role::Status, self.word("home_blocks.healthy"));
        let menu = self.label(div().id("rail.menu").child(Button::new("rail.menu-toggle").ghost().w_full()
            .accessibility_label(self.word("rail.menu"))
            .child(div().w_full().flex().items_center().justify_between()
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon("menu", "on-surface-variant")).child(self.word("rail.menu")))
                .child(self.icon("chevrons-up-down", "on-surface-variant")))
            .on_click(cx.listener(|this, _, _, cx| {
                this.footer_menu = !this.footer_menu;
                cx.notify();
            }))), Role::Button, self.word("rail.menu"));
        footer.when(available, |footer| footer.child(banner())).child(status)
            .when(self.workspace, |footer| footer.child(div().id("rail.menu-area").relative()
                .when(self.footer_menu, |row| row.child(div().absolute().bottom_full().mb(self.length("caption-gap")).w_full()
                    .p(self.length("caption-gap")).text_size(self.length("small-text"))
                    .text_color(self.color("on-surface-variant")).bg(self.color("surface-container-high"))
                    .border(self.length("hairline")).border_color(self.color("outline-variant"))
                    .rounded(self.length("item-radius"))
                    .children([
                        (Destination::Settings, "rail.settings", "settings"),
                        (Destination::Updates, "rail.update", "download"),
                    ].into_iter().map(|(destination, key, glyph)| self.destination_link(
                        div().flex().items_center().gap(self.length("item-gap")).p(self.length("item-gap"))
                            .child(self.icon(glyph, if destination == Destination::Updates && available { "primary" } else { "on-surface-variant" }))
                            .child(div().flex_1().child(self.word(key)))
                            .when(destination == Destination::Updates && available, |row| row.child(
                                div().size(self.length("status-dot")).rounded(self.length("pill-radius")).bg(self.color("primary")))),
                        destination, self.word(key), cx)))
                    .child(div().flex().items_center().gap(self.length("item-gap")).p(self.length("item-gap"))
                        .child(self.icon("moon", "on-surface-variant"))
                        .child(div().flex_1().child(self.word("rail.theme")))
                        .child(self.quiet(self.word("rail.dark"))))
                    .child(div().border_t(self.length("hairline")).border_color(self.color("outline-variant"))
                        .child(Button::new("rail.sign-in").ghost().w_full()
                            .accessibility_label(self.word("rail.sign_in")).disabled(true)
                            .child(div().w_full().flex().items_center().gap(self.length("item-gap"))
                                .child(self.icon("log-in", "on-surface-variant")).child(self.word("rail.sign_in")))))))
                .child(armada_mac_ui::interaction::hover_feedback(&self.look, "rail.menu", true, menu))))
    }

    fn rail_splitter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let handle = armada_mac_ui::rail::splitter(&self.look, "home.rail.resize", &self.rail_focus, self.rail_drag.is_some(),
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
                    if focus.is_focused(window) && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        this.navigate(destination, cx);
                        cx.stop_propagation();
                    }
                })))
            .on_click(cx.listener(move |this, _, _, cx| this.navigate(destination, cx))),
            Role::Button, label.to_owned());
        armada_mac_ui::interaction::hover_feedback(&self.look, id, true, target)
    }

    fn place_row(&self, place: &str, glyph: &str, cx: &mut Context<Self>) -> gpui::AnyElement {
        let destination = match place {
            "Home" => Some(Destination::Home),
            "Voyages" => Some(Destination::Voyages),
            "Inbox" => Some(Destination::Inbox),
            "Pull requests" => Some(Destination::PullRequests),
            "Artifacts" => Some(Destination::Artifacts),
            "Files" => Some(Destination::Files),
            "Skiffs" => Some(Destination::Skiffs),
            "Debug" => Some(Destination::Debug),
            "Crew" => Some(Destination::Crew),
            "Sittings" => Some(Destination::Sitting),
            _ => None,
        };
        let active = if self.workspace { destination.is_some() && destination == self.workspace_destination }
            else { place == "Home" && self.place() == Place::Home };
        let row = div().flex().items_center().gap(self.length("rail-workspace-inset")).px(self.length("rail-workspace-inset"))
            .py(self.length("rail-workspace-row-pad")).rounded(self.length("item-radius"))
            .when(active, |row| row.bg(self.color("panel")))
            .child(self.icon(glyph, if active { "primary" } else { "on-surface-variant" }))
            .child(self.quiet(place.to_owned()))
            .when_some(match place { "Pull requests" if !self.workspace => Some("8"), "Inbox" if !self.workspace => Some("3"), _ => None }, |row, count| {
                row.child(div().flex_1()).child(self.quiet(count).px(self.length("caption-gap"))
                    .rounded(self.length("pill-radius")).bg(self.color("primary-container")).text_color(self.color("primary")))
            });
        if let Some(destination) = destination.filter(|_| self.workspace) {
            self.destination_link(row, destination, place, cx)
        } else {
            row.into_any_element()
        }
    }

    fn pages(&self, folders: &[PageFolder], cx: &mut Context<Self>) -> Div {
        use gpui_component::input::{Input, InputEvent, InputState};
        let tone = "on-surface-variant";
        let query = self.pages_filter.as_ref().map_or_else(String::new, |input| input.read(cx).value().to_lowercase());
        let filter = self.label(div().id("home.pages.filter").cursor_pointer()
            .child(self.icon("search", tone))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.pages_filter.take().is_none() {
                    let input = cx.new(|cx| InputState::new(window, cx).placeholder("Filter pages"));
                    cx.subscribe(&input, |_, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    }).detach();
                    gpui::Focusable::focus_handle(input.read(cx), cx).focus(window, cx);
                    this.pages_filter = Some(input);
                }
                cx.notify();
            })), Role::Button, "Filter pages");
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
                .child(self.quiet("PAGES").text_size(self.length("label-text"))).child(filter))
            .children(self.pages_filter.as_ref().map(Input::new)).child(list)
    }

    fn header(&self, name: &str) -> impl IntoElement {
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
            .child(div().flex().gap(self.length("item-gap")).items_center().p(self.length("item-gap"))
                .bg(self.color("panel")).rounded(self.length("item-radius")).child(self.quiet("Weekly budget"))
                .child(div().w(self.length("compact-meter-width")).h(self.length("compact-meter-height"))
                    .rounded(self.length("pill-radius")).overflow_hidden().bg(self.color("surface-container-highest"))
                    .child(div().w(relative(data.budget.fraction())).h_full().bg(self.color("primary"))))
                .child(self.quiet(data.budget.used.clone())))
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
                    div().flex_1().min_w_0().h(self.length("post-height")).flex().flex_col().items_center().justify_center()
                        .rounded(self.length("post-radius"))
                        .border(self.length("hairline")).border_color(self.color("post-outline"))
                        .bg(self.color("surface-container-low"))
                        .children(self.avatars.get(post.avatar.as_str()).cloned().map(|avatar| {
                            div().size(self.length("avatar")).rounded(self.length("pill-radius"))
                                .border(self.length("focus-width")).border_color(self.color(tone))
                                .bg(self.color("surface-container")).overflow_hidden().mb(self.length("item-radius"))
                                .child(img(avatar).size_full())
                        }))
                        .child(self.title(post.name.clone()).text_size(self.length("body-text")).line_height(self.length("body-line")))
                        .child(self.quiet(post.state.clone()).text_size(self.length("label-text")).line_height(self.length("panel-gap"))
                            .mt(self.length("focus-width")).text_color(self.color(tone)))
                        .child(div().flex().mt(self.length("item-gap")).gap(self.length("focus-width")).children((0..5).map(|rank| {
                            div().w(self.length("rank-mark")).h(self.length("rank-height")).rounded(self.length("post-radius"))
                                .bg(self.color(if rank < post.rank { tone } else { "surface-container-highest" }))
                        })))
                        .child(self.quiet(post.trust.clone()).mt(self.length("caption-gap"))
                            .text_size(self.length("label-text")).line_height(self.length("panel-gap")))
                }))
                .child(div().flex_1().min_w_0().h(self.length("post-height")).flex().flex_col().items_center()
                    .justify_center().bg(self.color("post-empty-surface"))
                    .rounded(self.length("post-radius"))
                    .child(div().size(self.length("avatar")).rounded(self.length("pill-radius"))
                        .bg(self.color("panel")).mb(self.length("item-radius")).flex().items_center().justify_center()
                        .child(self.icon("plus", "on-surface-variant")))
                    .child(self.title("New post").text_size(self.length("body-text")).line_height(self.length("body-line")))
                    .child(self.quiet("Open").mt(self.length("focus-width"))
                        .text_size(self.length("label-text")).line_height(self.length("panel-gap")))))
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
                .bg(self.color("action")).text_color(self.color("on-primary"))
                .border(self.length("focus-width"))
                .border_color(if self.action.is_focused(window) { self.color("on-primary") } else { gpui::Hsla::default() })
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

    fn progress(&self) -> Div {
        self.card("panel")
            .child(self.title(self.block_title("fixture.home.progress")))
            .child(self.voyage_summary("Offline recovery", "First mate · Alignment ready", "Needs decision", "warning", "primary-container"))
            .child(self.voyage_summary(&self.spec.fields.progress.title, &self.spec.fields.progress.detail, "Building", "success", "success-container"))
    }

    fn voyage_summary(&self, title: &str, detail: &str, status: &str, tone: &str, fill: &str) -> Div {
        self.summary_card().flex_row().items_center().justify_between()
            .child(div().child(self.title(title.to_owned())).child(self.quiet(detail.to_owned())))
            .child(self.status(status, tone, fill))
    }

    fn budget(&self) -> Div {
        let budget = &self.spec.fields.budget;
        let tones = ["primary", "secondary", "tertiary"];
        self.card("panel")
            .child(div().flex().justify_between().child(self.title(self.block_title("fixture.home.budget"))).child(self.quiet(budget.reset.clone())))
            .child(div().flex().h(self.length("budget-meter")).overflow_hidden().rounded(self.length("pill-radius"))
                .bg(self.color("surface-container-low"))
                .children(budget.shares.iter().zip(tones).map(|((_, share), tone)| {
                    div().w(relative(f32::from(*share) / 100.)).bg(self.color(tone))
                })))
            .child(div().flex().flex_wrap().gap(self.length("item-gap"))
                .children(budget.shares.iter().zip(tones).map(|((name, share), tone)| {
                    div().flex().items_center().gap(self.length("caption-gap"))
                        .child(div().size(self.length("status-dot")).rounded(self.length("pill-radius")).bg(self.color(tone)))
                        .child(self.quiet(format!("{name} {share}%")))
                })))
    }

    fn block(&self, id: &str, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (label, content) = match id {
            "fixture.home.posts" => (self.block_title("fixture.home.posts"), self.posts()),
            "fixture.home.sitting" => (self.block_title("fixture.home.sitting"), self.next_sitting(window, cx)),
            "fixture.home.progress" => (self.block_title("fixture.home.progress"), self.progress()),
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
        let selected = self.inspector.as_ref().is_some_and(|inspector| inspector.id == id);
        let height = self.layout.height(id).map(gpui::px);
        let editor = self.block_resize_handle(id, group.clone(), cx);
        Some(self.label(div().id(id.to_owned()).group(group).relative().min_w_0()
            .child(div().id("body").when_some(height, |body, height| body.h(height).overflow_y_scroll())
                .child(content.when_some(height, |content, height| content.min_h(height))
                    .when(self.layout.muted_surface(id), |content| content.bg(self.color("surface-container-low")))))
            .when(selected, |block| block.border(self.length("focus-width")).border_color(self.color("primary")))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, _, window, cx| {
                this.inspect(block_id.clone(), window, cx);
                cx.stop_propagation();
            }))
            .child(handle).child(editor), Role::Group, self.block_title(id)))
    }

    fn drop_gap(&self, place: usize, index: usize, vertical: bool, dragging: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let tint = self.color("sitting-tint");
        let amber = self.color("primary");
        let text = self.color("on-primary");
        let subdued = self.color("sitting-border");
        let gap = div().id(("home.drop-gap", place)).flex_none().flex().items_center().justify_center()
            .rounded(self.length("post-radius"))
            .when(vertical, |line| line.w(self.length("grid-gap")).h_full())
            .when(!vertical, |line| line.h(self.length("grid-gap")).w_full())
            .when(dragging, |line| line.bg(tint).border(self.length("hairline")).border_color(subdued)
                .when(!vertical, |line| line.child(div().px(self.length("item-gap")).bg(amber)
                    .rounded(self.length("pill-radius")).text_color(text).child(self.word("home_blocks.drop")))))
            .when(dragging, |gap| gap.drag_over(move |style, _: &BlockDrag, _, _| style.bg(tint).border_color(amber)))
            .on_drop(cx.listener(move |this, drag: &BlockDrag, _, cx| {
                if this.move_block(&drag.0, index) {
                    cx.notify();
                }
            }));
        self.label(gap, Role::Group, format!("{} {}", self.word("home_blocks.drop"), place + 1))
    }

    fn overview(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let children = self.layout.order();
        let source = self.dragged_block.as_ref().and_then(|id| children.iter().position(|child| child == id));
        let dragging = cx.has_active_drag();
        let valid = |gap| dragging && source.is_some_and(|source| gap != source && gap != source + 1);
        let mut visible = children.iter().enumerate().filter(|(_, id)| !self.layout.hidden(id));
        let top = visible.next();
        let left = visible.next();
        let right = visible.collect::<Vec<_>>();
        let top_gap = top.map_or(children.len(), |(index, _)| index);
        let row_gap = left.map_or(children.len(), |(index, _)| index);
        let column_gap = right.first().map_or(children.len(), |(index, _)| *index);
        let end_gap = children.len();
        let top = top.and_then(|(_, id)| self.block(id, window, cx));
        let left = left.and_then(|(_, id)| self.block(id, window, cx));
        let right = right.into_iter().filter_map(|(_, id)| self.block(id, window, cx)).collect::<Vec<_>>();
        let hidden = children.iter().filter(|id| self.layout.hidden(id)).map(|id| {
            let block = id.clone();
            gpui_component::button::Button::new(format!("home.hidden.{block}"))
                .label(self.block_title(id)).on_click(cx.listener(move |this, _, window, cx| {
                    this.inspect(block.clone(), window, cx);
                }))
        }).collect::<Vec<_>>();
        div().flex().flex_col().px(self.length("shell-padding")).pb(self.length("shell-padding"))
            .child(self.drop_gap(0, top_gap, false, valid(top_gap), cx))
            .children(top)
            .child(self.drop_gap(1, row_gap, false, valid(row_gap), cx))
            .child(div().flex().items_stretch()
                .child(div().w(relative(0.58)).min_w_0().children(left))
                .child(self.drop_gap(2, column_gap, true, valid(column_gap), cx))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(self.length("card-padding")).children(right)))
            .child(self.drop_gap(3, end_gap, false, valid(end_gap), cx))
            .when(!hidden.is_empty(), |page| page.child(div().flex().flex_wrap().items_center().gap(self.length("item-gap"))
                .child(self.quiet(self.word("home_blocks.hidden_blocks"))).children(hidden)))
            .child(self.block_picker_prompt(cx))
    }

}

impl Render for HomeFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = if self.rail_only() { None } else { Some(match self.place() {
            Place::Home => div().child(self.header("home.title")).child(self.overview(window, cx)),
            Place::Sitting => div().child(self.header("sitting.title"))
                .child(div().p(self.length("shell-padding")).child(self.card("panel")
                    .child(self.title("Voyages for this Sitting"))
                    .children(self.spec.fields.next_sitting.items.iter().map(|item| self.item(item)))
                    .child(div().flex().child(self.action(BACK, window, cx))))),
        }) };
        let root = div().id("home-fixture").h_full().flex()
            .when(self.rail_only(), |root| root.w(self.rail_width + self.length("rail-splitter-width")).flex_none())
            .when(!self.rail_only(), |root| root.size_full())
            .track_focus(&self.focus)
            .font_family("Maritime Body").text_size(self.length("body-text")).line_height(self.length("body-line"))
            .bg(self.color("background")).text_color(self.color("on-surface"))
            .key_context(navigation::CONTEXT)
            .when(!self.workspace, |scope| scope
                .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
                .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx))))
            .on_key_down(cx.listener(Self::keyboard))
            .relative()
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                this.drag_block_size(event.position.y, cx);
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| this.finish_resize(cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| this.finish_resize(cx)))
            .child(self.rail(cx)).child(self.rail_splitter(cx))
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
                    .w(self.length("rail-max-width")).child(panel)
            })).into_any_element();
        if self.workspace { root } else { (self.host.root)(root) }
    }
}
