//! Find opens the same fixture routes as the workspace rail.

use super::{
    div, labelled, navigation, words, Button, Context, Entity, FocusHandle, Focusable, Input,
    InputState, Onboarding, Role, Route, ScrollHandle, Window,
};
use gpui::prelude::*;
use gpui_component::{button::ButtonVariants, input::InputEvent};

const ENTRIES: &[(&str, Route)] = &[
    ("onboarding.home", Route::Home),
    ("onboarding.voyages", Route::Voyages),
    ("pull_requests.title", Route::PullRequests),
    ("inbox.title", Route::Inbox),
    ("crew.title", Route::Crew),
    ("onboarding.sittings", Route::Sittings),
    ("files.title", Route::Files(None)),
    ("artifacts.title", Route::Artifacts),
    ("skiffs.title", Route::Skiffs),
    ("report.debug", Route::Debug),
    ("setup.project_settings", Route::ProjectSettings),
    ("preview_update.title", Route::Updates),
];

pub(super) struct Palette {
    input: Entity<InputState>,
    return_focus: Option<FocusHandle>,
    selected: usize,
    scroll: ScrollHandle,
    _changes: gpui::Subscription,
}

impl Onboarding {
    pub(super) fn open_command_palette(
        &mut self,
        _: &navigation::OpenCommandPalette,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.toggle_palette(window, cx);
    }

    pub(super) fn toggle_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.workspace_entered || self.report.is_some() {
            return;
        }
        if self.palette.is_some() {
            self.close_palette(window, cx);
            return;
        }
        let return_focus = window.focused(cx);
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(words::get("palette.placeholder")));
        let changes = cx.subscribe(&input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                if let Some(palette) = &mut this.palette {
                    palette.selected = 0;
                    palette.scroll.scroll_to_item(0);
                }
                cx.notify();
            }
        });
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.palette = Some(Palette {
            input,
            return_focus,
            selected: 0,
            scroll: ScrollHandle::new(),
            _changes: changes,
        });
        cx.notify();
    }

    fn close_palette(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.palette.take().and_then(|palette| palette.return_focus) {
            focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn command_palette(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let palette = self.palette.as_ref()?;
        let query = palette.input.read(cx).value().trim().to_lowercase();
        use armada_mac_home::PageId;
        use armada_mac_ui::workspace_page::Page;
        let pages = [
            PageId::FileViewerNotes,
            PageId::OfflineRecovery,
            PageId::SequoiaFocusSpec,
            PageId::ChangelogDraft,
        ];
        let matches: Vec<_> = ENTRIES
            .iter()
            .copied()
            .chain(pages.map(|page| (Self::page_words(page).0, Route::Page(page))))
            .chain(Page::ALL.map(|page| (page.title_key(), Route::Foundation(page))))
            .filter(|(key, _)| words::get(key).to_lowercase().contains(&query))
            .collect();
        let count = matches.len();
        let selected = palette.selected.min(count.saturating_sub(1));
        let route = matches.get(selected).map(|(_, route)| *route);
        Some(
            div()
                .id("palette.backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .bg(self.look.color("background").opacity(0.7))
                .flex()
                .justify_center()
                .items_start()
                .pt(self.look.length("shell-padding"))
                .on_click(cx.listener(|this, _, window, cx| this.close_palette(window, cx)))
                .capture_key_down(cx.listener(
                    move |this, event: &gpui::KeyDownEvent, window, cx| {
                        match event.keystroke.key.as_str() {
                            "escape" => this.close_palette(window, cx),
                            "up" | "down" | "tab" => {
                                if let Some(palette) = &mut this.palette {
                                    let k = &event.keystroke;
                                    let reverse =
                                        k.key == "up" || k.key == "tab" && k.modifiers.shift;
                                    palette.selected = if reverse {
                                        selected.saturating_sub(1)
                                    } else {
                                        (selected + 1).min(count.saturating_sub(1))
                                    };
                                    palette.scroll.scroll_to_item(palette.selected);
                                    cx.notify();
                                }
                            }
                            "enter" => {
                                if let Some(route) = route {
                                    this.close_palette(window, cx);
                                    this.go(route, window, cx);
                                }
                            }
                            _ => return,
                        }
                        cx.stop_propagation();
                    },
                ))
                .child(labelled(
                    self.card()
                        .id("palette.dialog")
                        .occlude()
                        .tab_group()
                        .on_click(|_, _, cx| cx.stop_propagation())
                        .w(gpui::relative(0.56))
                        .max_h(gpui::relative(0.8))
                        .child(Input::new(&palette.input))
                        .child(
                            div()
                                .id("palette.results")
                                .min_h_0()
                                .overflow_y_scroll()
                                .track_scroll(&palette.scroll)
                                .flex()
                                .flex_col()
                                .when(count == 0, |results| {
                                    results.child(words::get("palette.empty"))
                                })
                                .children(matches.into_iter().enumerate().map(
                                    |(index, (key, route))| {
                                        let button = Button::new(key).label(words::get(key));
                                        let button = if index == selected {
                                            button.primary()
                                        } else {
                                            button.ghost()
                                        };
                                        button.on_click(cx.listener(move |this, _, window, cx| {
                                            this.close_palette(window, cx);
                                            this.go(route, window, cx);
                                        }))
                                    },
                                )),
                        ),
                    Role::Dialog,
                    words::get("palette.title"),
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn command_palette_filters_and_opens_a_fixture_from_the_keyboard(
        cx: &mut gpui::TestAppContext,
    ) {
        cx.update(|cx| {
            cx.set_reduce_motion(true);
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| this.open_home(window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-k");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).palette.is_some()));
        cx.simulate_input("Offline recovery");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let app = view.read(cx);
            assert!(app.palette.is_none());
            assert_eq!(
                *app.route.current(),
                Route::Page(armada_mac_home::PageId::OfflineRecovery)
            );
        });
    }
}
