use gpui::{div, img, prelude::*, relative, svg, Context, Div, Hsla, MouseButton, Role, Window};

use super::{model::{Item, PageFolder}, HomeFixture, Place, BACK, OPEN};
use crate::labels::{label_root, labelled};
use crate::navigation;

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
        div().flex().flex_col().gap(self.length("panel-gap")).p(self.length("card-padding"))
            .bg(self.color(token)).border(self.length("hairline"))
            .border_color(self.color("outline-variant")).rounded(self.length("panel-radius"))
    }

    fn icon(&self, name: &str, tone: &str) -> gpui::Svg {
        svg().path(format!("icons/{name}.svg")).size(self.length("glyph-size"))
            .text_color(self.color(tone)).flex_none()
    }

    fn rail(&self) -> impl IntoElement {
        let data = &self.spec.fields;
        let glyphs = ["house", "sailboat", "inbox", "files", "ship", "layers", "plug", "bug", "users", "calendar"];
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
                .children(data.places.iter().zip(glyphs).map(|(place, glyph)| {
                    let active = place == "Home" && self.place() == Place::Home;
                    div().flex().items_center().px(self.length("item-gap")).py(self.length("nav-row-vertical")).gap(self.length("item-gap"))
                        .rounded(self.length("item-radius"))
                        .when(active, |row| row.bg(self.color("panel")))
                        .child(self.icon(glyph, if active { "primary" } else { "on-surface-variant" }))
                        .child(place.clone())
                        .when(place == "Inbox", |row| row.child(div().flex_1())
                            .child(self.quiet("3").px(self.length("caption-gap")).rounded(self.length("pill-radius"))
                                .bg(self.color("primary-container")).text_color(self.color("primary"))))
                })))
            .child(self.pages(&data.pages))
            .child(div().flex_1())
            .child(div().flex().flex_col().gap(self.length("item-gap"))
                .border_t(self.length("hairline")).border_color(self.color("outline-variant")).pt(self.length("panel-gap"))
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon("sliders-horizontal", "on-surface-variant")).child(self.quiet("Window tools")))
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(div().size(self.length("status-dot")).rounded(self.length("pill-radius")).bg(self.color("success")))
                    .child(self.quiet("Main healthy").text_color(self.color("success"))))
                .child(div().flex().items_center().gap(self.length("item-gap")).p(self.length("item-gap"))
                    .bg(self.color("sitting-tint")).rounded(self.length("item-radius"))
                    .border(self.length("hairline")).border_color(self.color("sitting-border"))
                    .child(self.icon("refresh-cw", "primary"))
                    .child(div().child(self.quiet("Restart to see it").text_color(self.color("primary")))
                        .child(self.quiet("Armada and Fleet")))))
    }

    fn rail_splitter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let handle = div().id("home.rail.resize").absolute().top_0().bottom_0()
            .left(self.rail_width - self.length("caption-gap"))
            .w(self.length("item-gap")).cursor_col_resize().flex().justify_center()
            .hover(|style| style.bg(self.color("surface-container-high")))
            .when(self.rail_drag.is_some(), |handle| handle.bg(self.color("primary")))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, event: &gpui::MouseDownEvent, _, cx| {
                this.rail_drag = Some((event.position.x, this.rail_width));
                cx.notify();
            }));
        labelled(handle, Role::Splitter, crate::words::get("module.resize"))
    }

    fn pages(&self, folder: &PageFolder) -> Div {
        let tone = "on-surface-variant";
        div().flex().flex_col().gap(self.length("caption-gap"))
            .child(self.quiet("PAGES").px(self.length("item-gap")).pb(self.length("caption-gap"))
                .text_size(self.length("label-text")).line_height(self.length("panel-gap")))
            .child(div().flex().items_center().justify_between()
                .px(self.length("item-radius")).py(self.length("nav-row-vertical"))
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon("folder-open", tone))
                    .child(self.quiet(folder.name.clone())))
                .child(self.icon("chevron-down", tone).size(self.length("panel-gap"))))
            .children(folder.children.iter().map(|page| {
                div().flex().items_center().gap(self.length("item-gap"))
                    .pl(self.length("header-padding")).pr(self.length("item-radius")).py(self.length("caption-gap"))
                    .child(self.icon(&page.icon, tone).size(self.length("page-glyph-size")))
                    .child(self.quiet(page.name.clone()))
            }))
    }

    fn header(&self, name: &str) -> impl IntoElement {
        let data = &self.spec.fields;
        div().flex().items_end().justify_between()
            .px(self.length("shell-padding")).pt(self.length("header-padding")).pb(self.length("header-bottom"))
            .bg(self.color("surface")).border_b(self.length("hairline")).border_color(self.color("outline-variant"))
            .child(div().flex().flex_col().gap(self.length("caption-gap"))
                .child(self.quiet(data.day.to_uppercase()).text_color(self.color("secondary"))
                    .text_size(self.length("date-text")).line_height(self.length("date-line")))
                .child(labelled(self.title(self.heading(name)).id("home-fixture-heading")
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
                    .child(labelled(self.title(self.heading("home.posts")).id("home.posts"), Role::Heading, self.heading("home.posts"))))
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
        labelled(
            div().id(id).track_focus(&self.action).tab_stop(true)
                .cursor_pointer().hover(move |style| style.bg(hover)).active(move |style| style.bg(pressed))
                .bg(self.color("action")).text_color(self.color("on-primary"))
                .border(self.length("focus-width"))
                .border_color(if self.action.is_focused(window) { self.color("on-primary") } else { gpui::Hsla::default() })
                .px(self.length("action-padding")).py(self.length("item-gap")).rounded(self.length("item-radius"))
                .child(caption.clone()).on_click(cx.listener(|this, _, window, cx| this.activate(window, cx))),
            Role::Button, caption,
        )
    }

    fn next_sitting(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let sitting = &self.spec.fields.next_sitting;
        self.card("sitting-tint").p(self.length("sitting-padding")).border_color(self.color("sitting-border"))
            .child(div().flex().items_center().justify_between()
                .child(div().flex().items_center().gap(self.length("item-gap"))
                    .child(self.icon("clock", "primary"))
                    .child(labelled(self.title(self.heading("home.next-sitting")).id("home.next-sitting"),
                        Role::Heading, self.heading("home.next-sitting")))
                    .child(self.quiet(sitting.time.clone()).text_color(self.color("primary"))))
                .child(self.status(&sitting.status, "warning", "primary-container")))
            .child(div().children(sitting.items.iter().map(|item| self.item(item))))
            .child(div().flex().items_center().justify_between().pt(self.length("caption-gap"))
                .child(self.action(OPEN, window, cx)).child(self.quiet(sitting.waiting.clone())))
    }

    fn status(&self, label: &str, tone: &str, fill: &str) -> Div {
        div().flex().items_center().gap(self.length("caption-gap")).px(self.length("item-gap"))
            .rounded(self.length("pill-radius")).bg(self.color(fill))
            .child(div().size(self.length("status-dot")).rounded(self.length("pill-radius")).bg(self.color(tone)))
            .child(self.quiet(label.to_owned()).text_color(self.color(tone)))
    }

    fn progress(&self) -> Div {
        self.card("panel").child(div().flex().justify_between()
                        .child(self.title(crate::words::get("home_blocks.progress"))).child(self.status("Building", "secondary", "secondary-container")))
            .child(self.item(&self.spec.fields.progress))
    }

    fn budget(&self) -> Div {
        let budget = &self.spec.fields.budget;
        let tones = ["primary", "secondary", "tertiary"];
        self.card("panel")
            .child(div().flex().justify_between().child(self.title(crate::words::get("home_blocks.budget"))).child(self.quiet(budget.reset.clone())))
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
            "fixture.home.posts" => (self.heading("home.posts"), self.posts()),
            "fixture.home.sitting" => (self.heading("home.next-sitting"), self.next_sitting(window, cx)),
            "fixture.home.progress" => (crate::words::get("home_blocks.progress").to_owned(), self.progress()),
            "fixture.home.budget" => (crate::words::get("home_blocks.budget").to_owned(), self.budget()),
            _ => return None,
        };
        let drag_label = format!("{} {label}", crate::words::get("home_blocks.move"));
        let background = self.color("surface-container-high");
        let target = id.to_owned();
        let group = id.to_owned();
        let handle = labelled(
            div().id("move").absolute().left(-self.length("grid-gap")).top_0()
                .w(self.length("grid-gap")).h(self.length("grid-gap")).flex().items_center().justify_center()
                .cursor_grab().opacity(0.).hover(|style| style.opacity(1.)).group_hover(group.clone(), |style| style.opacity(1.))
                .child(self.icon("grip-vertical", "on-surface-variant"))
                .on_drag(BlockDrag(id.to_owned()), move |_, _, _, cx| {
                    cx.stop_propagation();
                    cx.new(|_| BlockDragPreview { label: label.clone(), background })
                }),
            Role::Button, drag_label,
        );
        Some(div().id(id.to_owned()).group(group).relative().min_w_0().child(content).child(handle)
            .drag_over(move |style, _: &BlockDrag, _, _| style.bg(background))
            .on_drop(cx.listener(move |this, drag: &BlockDrag, _, cx| {
                if this.swap_blocks(&drag.0, &target) {
                    cx.notify();
                }
            })))
    }

    fn overview(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let children = self.spec.slots.get("overview").map(|slot| slot.children.as_slice()).unwrap_or(&[]);
        let mut blocks = children.iter().filter_map(|id| self.block(id, window, cx));
        let top = blocks.next();
        let left = blocks.next();
        let right = blocks.collect::<Vec<_>>();
        div().flex().flex_col().gap(self.length("grid-gap")).p(self.length("shell-padding"))
            .children(top)
            .child(div().flex().items_start().gap(self.length("grid-gap"))
                .child(div().w(relative(0.58)).min_w_0().children(left))
                .child(div().flex_1().min_w_0().flex().flex_col().gap(self.length("card-padding")).children(right)))
    }

}

impl Render for HomeFixture {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match self.place() {
            Place::Home => div().child(self.header("home.title")).child(self.overview(window, cx)),
            Place::Sitting => div().child(self.header("sitting.title"))
                .child(div().p(self.length("shell-padding")).child(self.card("panel")
                    .child(self.title("Voyages for this Sitting"))
                    .children(self.spec.fields.next_sitting.items.iter().map(|item| self.item(item)))
                    .child(div().flex().child(self.action(BACK, window, cx))))),
        };
        label_root(div().id("home-fixture").size_full().flex().track_focus(&self.focus)
            .font_family("Maritime Body").text_size(self.length("body-text")).line_height(self.length("body-line"))
            .bg(self.color("background")).text_color(self.color("on-surface"))
            .key_context(navigation::CONTEXT)
            .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
            .on_key_down(cx.listener(Self::keyboard))
            .relative()
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                if let Some((start, width)) = this.rail_drag {
                    let min = this.length("rail-min-width");
                    let max = (window.viewport_size().width - this.length("rail-width"))
                        .min(this.length("rail-max-width")).max(min);
                    this.rail_width = (width + event.position.x - start).clamp(min, max);
                    cx.notify();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.rail_drag.take().is_some() {
                    cx.notify();
                }
            }))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, _, cx| {
                if this.rail_drag.take().is_some() {
                    cx.notify();
                }
            }))
            .child(self.rail())
            .child(div().id("home-workspace").flex_1().min_w_0().overflow_y_scroll().child(content))
            .child(self.rail_splitter(cx)))
    }
}
