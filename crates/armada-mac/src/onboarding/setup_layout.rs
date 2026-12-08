use gpui::{div, relative, prelude::*, Context, Div, Role, ScrollHandle};
use gpui_component::{button::Button, input::Input, checkbox::Checkbox, switch::Switch, Disableable, Selectable};

use super::{label_root, labelled, navigation, words, Onboarding, Route, REPOSITORIES};

const STEPS: [(Route, &str, &str, &str); 3] = [
    (Route::Repositories, "setup.create", "setup.create_subtitle", "setup.create_title"),
    (Route::Discovery, "setup.discover", "setup.discover_subtitle", "setup.discover_title"),
    (Route::SetupSitting, "onboarding.setup_sitting", "setup.sitting_subtitle", "setup.sitting_title"),
];

impl Onboarding {
    pub(super) fn setup_step(&self) -> Option<usize> {
        STEPS.iter().position(|step| step.0 == *self.route.current())
    }

    pub(super) fn setup_shell(&self, step: usize, content: Div, scroll: ScrollHandle, cx: &mut Context<Self>) -> crate::labels::Labelled {
        let look = &self.look;
        let (_, label, _, heading) = STEPS[step];
        let quiet = look.color("on-surface-variant");
        let border = look.color("outline-variant");
        let hairline = look.length("hairline");
        let rail = div().w(relative(0.25)).flex_shrink_0().h_full()
            .bg(look.color("surface-dim")).border_r(hairline).border_color(border)
            .p(look.length("card-padding")).flex().flex_col().gap(look.length("item-gap"))
            .child(div().mb(look.length("rail-padding")).flex().flex_col().gap(look.length("caption-gap"))
                .child(div().text_size(look.length("label-text")).text_color(quiet).child(words::get("setup.flow")))
                .child(div().text_size(look.length("small-text")).text_color(quiet).child(words::get("setup.flow_summary"))))
            .children(STEPS.iter().enumerate().map(|(index, &(route, name, detail, _))| {
                div().flex().flex_col().p(look.length("item-gap")).rounded(look.length("item-radius"))
                    .bg(look.color(if step == index { "surface-container" } else { "surface-container-low" }))
                    .border(hairline).border_color(look.color(if step == index { "primary" } else { "outline-variant" }))
                    .child(Button::new(("setup.step", index)).label(words::get(name))
                        .selected(step == index).disabled(index > self.furthest_setup_step)
                        .on_click(cx.listener(move |this, _, window, cx| this.go(route, window, cx))))
                    .child(div().px(look.length("item-gap")).text_size(look.length("label-text"))
                        .text_color(quiet).child(words::get(detail)))
            }))
            .child(div().text_color(quiet).text_size(look.length("small-text")).child(words::get("setup.first_voyage")));
        let reduced_motion = cx.reduce_motion();
        let header = div().h(look.length("setup-bar-height")).flex_shrink_0().w_full().flex().items_center()
            .justify_between().px(look.length("sitting-padding"))
            .bg(look.color("surface-dim")).border_b(hairline).border_color(border)
            .child(div().flex().items_center().gap(look.length("rail-padding"))
                .child(div().font_weight(look.weight("title-weight"))
                    .child(format!("{} · {}", words::get("window.title"), self.project.read(cx).value())))
                .child(Button::new("onboarding.back").label(words::get("onboarding.back"))
                    .disabled(!self.route.can_back()).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))))
                .child(Button::new("onboarding.forward").label(words::get("onboarding.forward"))
                    .disabled(!self.route.can_forward()).on_click(cx.listener(|this, _, window, cx| this.forward(window, cx))))
                .child(div().text_size(look.length("label-text")).text_color(quiet).child(words::get(label))))
            .child(div().flex().items_center().gap(look.length("item-gap"))
                .when(self.install.is_some(), |row| row.child(self.action(
                    self.update_status.entry_word(), true, false, cx,
                    |this, window, cx| this.go(Route::Updates, window, cx))))
                .child(Button::new("setup.motion")
                    .label(words::get(if reduced_motion { "setup.motion_on" } else { "setup.motion_off" }))
                    .on_click(cx.listener(move |_, _, _, cx| {
                        cx.set_reduce_motion(!reduced_motion);
                        cx.notify();
                    })))
                .child(div().px(look.length("item-gap")).py(look.length("caption-gap"))
                    .rounded(look.length("pill-radius")).bg(look.color("warning-container"))
                    .text_color(look.color("on-warning-container")).text_size(look.length("label-text"))
                    .child(words::get("setup.in_progress"))));
        let title = labelled(div().id("setup.heading").font_weight(look.weight("setup-heading-weight")).text_size(look.length("header-padding"))
            .line_height(look.length("setup-heading-line")).child(words::get(heading)), Role::Heading, words::get(heading));
        let body = div().id("setup-content").flex_1().min_w_0().h_full()
            .overflow_y_scroll().track_scroll(&scroll).p(look.length("header-padding")).max_w(look.length("setup-content-width"))
            .flex().flex_col().gap(look.length("card-padding"))
            .child(div().flex().flex_col().gap(look.length("caption-gap"))
                .child(div().text_size(look.length("label-text")).text_color(look.color("secondary"))
                    .child(format!("{} · {}", step + 1, words::get(label))))
                .child(title))
            .child(content);
        label_root(div().id("onboarding").size_full().flex().flex_col()
            .font_family("Maritime Body").text_size(look.length("body-text"))
            .line_height(look.length("body-line")).bg(look.color("surface")).text_color(look.color("on-surface"))
            .track_focus(&self.focus).key_context(navigation::CONTEXT)
            .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
            .child(header).child(div().flex().flex_1().min_h_0().child(rail).child(body)))
    }

    pub(super) fn setup_context(&self, messages: [&'static str; 3]) -> Div {
        let look = &self.look;
        div().flex().gap(look.length("rail-padding")).p(look.length("action-padding"))
            .bg(look.color("surface-container-low")).border(look.length("hairline"))
            .border_color(look.color("outline-variant")).rounded(look.length("item-radius"))
            .text_size(look.length("small-text"))
            .children(messages.into_iter().zip(["on-surface", "secondary", "warning"])
                .map(|(text, color)| div().flex_1().min_w_0().text_color(look.color(color)).child(words::get(text))))
    }

    pub(super) fn setup_repositories(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let quiet = look.color("on-surface-variant");
        let row = || div().flex().gap(look.length("panel-gap"));
        let card = || self.card().flex_1().min_w_0();
        let details = ["setup.repo_web", "setup.repo_api", "setup.repo_docs"];
        div().flex().flex_col().gap(look.length("card-padding"))
            .child(self.setup_context(["setup.you_can", "setup.armada_does", "setup.holds"]))
            .child(row()
                .child(card().child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.project_name")))
                    .child(labelled(div().id("setup.project-name").w_full().child(Input::new(&self.project)), Role::TextInput,
                        words::get("onboarding.project_name"))))
                .child(card().flex_row().items_center().justify_between()
                    .child(div().flex().flex_col().gap(look.length("caption-gap"))
                        .child(div().font_weight(look.weight("title-weight")).child(words::get("setup.rollout")))
                        .child(div().text_color(quiet).text_size(look.length("small-text")).child(words::get("setup.rollout_detail"))))
                    .child(Switch::new("setup.rollout").checked(self.rollout).color(look.color("primary"))
                        .accessibility_label(words::get("setup.rollout"))
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.rollout = *checked;
                            cx.notify();
                        })))))
            .child(self.card()
                .child(div().font_weight(look.weight("title-weight")).child(words::get("onboarding.repositories")))
                .child(row().children(REPOSITORIES.iter().zip(details).map(|(repo, detail)| {
                    div().flex_1().min_w_0().flex().flex_col().gap(look.length("caption-gap"))
                        .p(look.length("rail-padding")).bg(look.color("surface-container-low"))
                        .rounded(look.length("item-radius")).child(div().font_weight(look.weight("title-weight")).child(*repo))
                        .child(div().text_color(quiet).text_size(look.length("label-text"))
                            .child(format!("~/Code/{repo}")).child(div().child(words::get(detail))))
                })))
                .child(div().border_t(look.length("hairline")).border_color(look.color("outline-variant"))
                    .pt(look.length("item-gap")).child(words::get("onboarding.quartermaster"))
                    .child(row().children([
                        ["onboarding.manifests", "onboarding.landing", "setup.crew"],
                        ["onboarding.catalogs", "onboarding.signals", ""],
                    ].into_iter().enumerate().map(|(column, items)| {
                        div().flex_1().flex().flex_col().gap(look.length("caption-gap"))
                            .children(items.into_iter().enumerate().filter(|(_, item)| !item.is_empty())
                                .map(|(row, item)| {
                                    let index = row * 2 + column;
                                    Checkbox::new(("setup.check", index)).label(words::get(item))
                                        .checked(self.checklist[index]).on_change(cx.listener(move |this, checked: &bool, _, cx| {
                                            this.checklist[index] = *checked;
                                            cx.notify();
                                        }))
                                }))
                    })))))
            .child(div().flex().justify_end().child(self.action("onboarding.start", true, true, cx, Self::start)))
    }
}
