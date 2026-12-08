//! Native first-run fixture. Draft fields belong to the window, across route changes.

use gpui::{div, prelude::*, App, Context, Entity, Focusable, FocusHandle, TitlebarOptions, Window, WindowOptions};
use gpui_component::{button::{Button, ButtonCustomVariant, ButtonVariants}, input::{Input, InputState}, Disableable};

use crate::{look::home_fixture_tokens as tokens, navigation::{self, History}, words};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Route {
    Repositories,
    Discovery,
}

struct Onboarding {
    route: History<Route>,
    project: Entity<InputState>,
    focus: FocusHandle,
    look: tokens::Tokens,
}

impl Onboarding {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let project = cx.new(|cx| InputState::new(window, cx).default_value("Shop"));
        let focus = cx.focus_handle();
        project.read(cx).focus_handle(cx).focus(window, cx);
        Self { route: History::new(Route::Repositories), project, focus, look: tokens::Tokens::load() }
    }

    fn card(&self) -> gpui::Div {
        div().flex().flex_col().gap(self.look.length("item-gap"))
            .p(self.look.length("card-padding")).rounded(self.look.length("panel-radius"))
            .bg(self.look.color("surface-container"))
            .border(self.look.length("hairline")).border_color(self.look.color("outline-variant"))
    }

    fn forward(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.route.forward() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.route.back() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.project.read(cx).value().trim().is_empty() {
            return;
        }
        if self.route.open(Route::Discovery) {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    fn repositories(&self, cx: &mut Context<Self>) -> gpui::Div {
        let card = self.card()
            .child(words::get("onboarding.project_name"))
            .child(Input::new(&self.project).appearance(false))
            .child(words::get("onboarding.repositories"))
            .children(["shop-web", "shop-api", "shop-docs"].into_iter().map(|repo| {
                div().p(self.look.length("item-gap")).rounded(self.look.length("item-radius"))
                    .bg(self.look.color("surface-container-low")).child(repo)
            }));
        let setup = self.card().child(words::get("onboarding.quartermaster"))
            .children([
                "onboarding.manifests", "onboarding.catalogs", "onboarding.landing", "onboarding.signals",
            ].into_iter().map(|item| div().child(words::get(item))));
        let accent = ButtonCustomVariant::new(cx).color(self.look.color("primary"))
            .foreground(self.look.color("on-primary")).hover(self.look.color("primary-hover"))
            .active(self.look.color("primary-pressed"));
        div().flex().flex_col().gap(self.look.length("panel-gap")).child(card).child(setup)
            .child(div().flex().justify_end().child(Button::new("onboarding.start")
                .label(words::get("onboarding.start")).custom(accent)
                .on_click(cx.listener(|this, _, window, cx| this.start(window, cx)))))
    }

    fn discovery(&self, cx: &App) -> gpui::Div {
        self.card().child(self.project.read(cx).value().trim().to_owned())
            .children([
                ("shop-web", "onboarding.checked", "success"),
                ("shop-api", "onboarding.credential_needed", "warning"),
                ("shop-docs", "onboarding.unchecked", "on-surface-variant"),
            ].into_iter().map(|(repo, status, tone)| {
                div().flex().justify_between().gap(self.look.length("item-gap"))
                    .p(self.look.length("item-gap")).bg(self.look.color("surface-container-low"))
                    .rounded(self.look.length("item-radius")).child(repo)
                    .child(div().text_color(self.look.color(tone)).child(words::get(status)))
            }))
    }
}

impl Render for Onboarding {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, content) = match self.route.current() {
            Route::Repositories => ("onboarding.title", self.repositories(cx)),
            Route::Discovery => ("onboarding.discovery", self.discovery(cx)),
        };
        div().id("onboarding").track_focus(&self.focus).key_context(navigation::CONTEXT)
            .on_action(cx.listener(|this, _: &navigation::Back, window, cx| this.back(window, cx)))
            .on_action(cx.listener(|this, _: &navigation::Forward, window, cx| this.forward(window, cx)))
            .size_full().overflow_y_scroll().bg(self.look.color("surface")).text_color(self.look.color("on-surface"))
            .p(self.look.length("shell-padding")).flex().flex_col().gap(self.look.length("grid-gap"))
            .child(div().flex().items_center().justify_between()
                .child(div().text_size(self.look.length("display-text")).child(words::get(title)))
                .child(div().flex().gap(self.look.length("item-gap"))
                    .child(Button::new("onboarding.back").label(words::get("onboarding.back"))
                        .disabled(!self.route.can_back()).on_click(cx.listener(|this, _, window, cx| this.back(window, cx))))
                    .child(Button::new("onboarding.forward").label(words::get("onboarding.forward"))
                        .disabled(!self.route.can_forward()).on_click(cx.listener(|this, _, window, cx| this.forward(window, cx))))))
            .child(content)
    }
}

pub(crate) fn open(cx: &mut App) {
    navigation::bind(cx);
    let options = WindowOptions {
        titlebar: Some(TitlebarOptions { title: Some(words::get("window.title").into()), ..Default::default() }),
        ..Default::default()
    };
    if let Err(why) = cx.open_window(options, |window, cx| cx.new(|cx| Onboarding::new(window, cx))) {
        crate::log::warn("the onboarding fixture did not open", [("why", why.to_string().into())]);
        cx.quit();
        return;
    }
    cx.on_window_closed(|cx, _| {
        if cx.windows().is_empty() {
            cx.quit();
        }
    }).detach();
    cx.activate(true);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn onboarding_history_preserves_the_edited_project_name(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-a");
        cx.simulate_input("Harbor Shop");

        cx.update(|window, cx| view.update(cx, |view, cx| view.start(window, cx)));
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Discovery));

        cx.simulate_keystrokes("cmd-[");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let view = view.read(cx);
            assert!(*view.route.current() == Route::Repositories);
            assert_eq!(view.project.read(cx).value().as_ref(), "Harbor Shop");
        });

        cx.simulate_keystrokes("cmd-]");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(*view.read(cx).route.current() == Route::Discovery));
    }
}
