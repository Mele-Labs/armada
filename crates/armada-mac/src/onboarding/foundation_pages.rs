//! Workspace pages with stable sections and the same saved layout model as Home.

use armada_mac_ui::workspace_page::Page;
use gpui_component::Selectable;

use super::*;

#[derive(Default)]
pub(super) struct Pages {
    layouts: BTreeMap<Page, armada_mac_home::Layout>,
    controls: Option<Controls>,
    plugin_checked: bool,
}

struct Controls {
    focus: FocusHandle,
    return_to: FocusHandle,
}

#[derive(Clone, Copy)]
struct Section {
    key: &'static str,
    title: &'static str,
}

impl Section {
    const fn new(key: &'static str, title: &'static str) -> Self {
        Self { key, title }
    }
}

fn sections(page: Page) -> [Section; 2] {
    match page {
        Page::Projects => [Section::new("project", "foundation.current_project"), Section::new("repositories", "onboarding.repositories")],
        Page::Design => [Section::new("palette", "foundation.semantic_colors"), Section::new("controls", "foundation.controls")],
        Page::Plugins => [Section::new("tool", "foundation.artifact_tool"), Section::new("result", "foundation.tool_result")],
        Page::Pacing => [Section::new("budget", "home_blocks.budget"), Section::new("work", "foundation.work_queue")],
        Page::Notifications => [Section::new("activity", "foundation.activity"), Section::new("source", "inbox.title")],
        Page::AppSettings => [Section::new("appearance", "foundation.appearance"), Section::new("preferences", "foundation.app_preferences")],
        Page::Shortcuts => [Section::new("navigation", "foundation.navigation"), Section::new("layout", "foundation.layout_controls")],
    }
}

fn defaults(page: Page) -> armada_mac_home::Layout {
    armada_mac_home::Layout::new(sections(page).into_iter().map(|section| section.key.to_owned()).collect())
}

fn layout_path(page: Page) -> Option<std::path::PathBuf> {
    // A headless fixture and a dev binary never write a person's saved Preview layout.
    preview_update::Install::current()?;
    crate::fleet::support_dir().map(|dir| dir.join("armada-mac").join("page-layouts").join(format!("{}.json", page.id())))
}

impl Pages {
    pub(super) fn load() -> Self {
        let layouts = Page::ALL.into_iter().map(|page| {
            let defaults = defaults(page);
            let layout = layout_path(page).and_then(|path| armada_mac_home::Layout::read(&path, &defaults).ok())
                .unwrap_or(defaults);
            (page, layout)
        }).collect();
        Self { layouts, ..Self::default() }
    }

    pub(super) fn close_controls(&mut self) {
        self.controls = None;
    }
}

impl Onboarding {
    pub(super) fn toggle_foundation_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.route.current(), Route::Foundation(_)) {
            return;
        }
        if let Some(controls) = self.foundation_pages.controls.take() {
            controls.return_to.focus(window, cx);
        } else {
            let return_to = window.focused(cx).unwrap_or_else(|| self.focus.clone());
            let focus = cx.focus_handle();
            focus.focus(window, cx);
            self.foundation_pages.controls = Some(Controls { focus, return_to });
        }
        cx.notify();
    }

    fn update_foundation_layout(&mut self, page: Page, edit: impl FnOnce(&mut armada_mac_home::Layout), cx: &mut Context<Self>) {
        let Some(layout) = self.foundation_pages.layouts.get_mut(&page) else { return };
        edit(layout);
        if let Some(path) = layout_path(page) {
            if let Err(why) = layout.save(&path) {
                crate::log::warn("page layout could not be saved", [("why", why.to_string().into())]);
            }
        }
        cx.notify();
    }

    fn foundation_link(&self, page: Page, cx: &mut Context<Self>) -> AnyElement {
        self.action(page.title_key(), true, false, cx, move |this, window, cx| this.go(Route::Foundation(page), window, cx))
    }

    pub(super) fn foundation_page(&self, page: Page, cx: &mut Context<Self>) -> Div {
        let Some(layout) = self.foundation_pages.layouts.get(&page) else { return div() };
        let look = &self.look;
        let open = self.foundation_pages.controls.is_some();
        let controls = if open { "foundation.close_layout" } else { "foundation.customize_layout" };
        let sections = sections(page);
        let order: Vec<_> = layout.order().iter().filter_map(|id| sections.iter().find(|section| section.key == id)).copied().collect();
        let heading = div().flex().items_center().justify_between()
            .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                .text_color(look.color("on-surface-variant")).child(self.project.read(cx).value()))
            .child(labelled(div().id("foundation.layout-toggle").child(Button::new("foundation.toggle-layout")
                .label(words::get(controls)).on_click(cx.listener(|this, _, window, cx| this.toggle_foundation_controls(window, cx)))),
                Role::Button, words::get(controls)));
        let page_body = div().flex().flex_col().gap(look.length("panel-gap")).child(heading);
        let page_body = if let Some(controls) = &self.foundation_pages.controls {
            page_body.child(self.card().id("foundation.layout-controls").track_focus(&controls.focus)
                .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        this.toggle_foundation_controls(window, cx);
                        cx.stop_propagation();
                    }
                }))
                .child(self.action("foundation.reset_layout", true, false, cx, move |this, _, cx| {
                    this.update_foundation_layout(page, |layout| *layout = defaults(page), cx);
                }))
                .children(order.iter().enumerate().map(|(index, section)| {
                    let id = section.key;
                    let hidden = layout.hidden(id);
                    let control = |key: &'static str, enabled: bool, label: &'static str| {
                        let label = format!("{} {}", words::get(key), words::get(label));
                        Button::new(format!("foundation.{id}.{key}")).label(label.clone()).accessibility_label(label).disabled(!enabled)
                    };
                    crate::chartroom::list_row(look).flex_wrap()
                        .child(div().flex_1().child(words::get(section.title)))
                        .child(control(if hidden { "foundation.show" } else { "foundation.hide" }, true, section.title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.update_foundation_layout(page, |layout| layout.toggle_visibility(id), cx);
                            })))
                        .child(control(if layout.muted_surface(id) { "home_blocks.default_surface" } else { "home_blocks.muted_surface" },
                            true, section.title).on_click(cx.listener(move |this, _, _, cx| {
                                this.update_foundation_layout(page, |layout| layout.toggle_surface(id), cx);
                            })))
                        .child(control("foundation.move_up", index > 0, section.title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.update_foundation_layout(page, |layout| {
                                    layout.move_block(id, index.saturating_sub(1));
                                }, cx);
                            })))
                        .child(control("foundation.move_down", index + 1 < order.len(), section.title)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.update_foundation_layout(page, |layout| { layout.move_block(id, index + 2); }, cx);
                            })))
                })))
        } else { page_body };
        page_body.children(order.into_iter().filter(|section| !layout.hidden(section.key)).map(|section| {
            let id = format!("foundation.{}.{}", page.id(), section.key);
            let name = words::get(section.title);
            let content = self.foundation_section(page, section.key, cx);
            labelled(self.card().id(id).when_some(layout.surface(section.key), |card, surface| card.bg(look.color(surface)))
                .child(div().font_family("Voyage Label")
                    .font_weight(look.weight("title-weight")).child(name)).child(content)
                .on_mouse_down(MouseButton::Right, cx.listener(|this, _, window, cx| {
                    if this.foundation_pages.controls.is_none() {
                        this.toggle_foundation_controls(window, cx);
                    }
                    cx.stop_propagation();
                })), Role::Group, name)
        }))
    }

    pub(super) fn project_settings_page(&self, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let title = |key| div().font_family("Voyage Label").font_weight(look.weight("title-weight")).child(words::get(key));
        let quiet = |key| div().text_color(look.color("on-surface-variant")).child(words::get(key));
        let page = div().flex().flex_col().gap(look.length("panel-gap"))
            .child(div().flex().items_start().gap(look.length("panel-gap"))
                .child(self.card().flex_1().min_w_0().child(title("setup.rollout"))
                    .child(quiet("setup.rollout_detail"))
                    .child(div().flex().items_center().gap(look.length("item-gap"))
                        .child(quiet(if self.rollout { "setup.enabled" } else { "setup.disabled" }))
                        .child(gpui_component::switch::Switch::new("settings.voyages")
                        .checked(self.rollout).color(look.color("primary")).accessibility_label(words::get("setup.rollout"))
                        .on_change(cx.listener(|this, checked: &bool, _, cx| {
                            this.rollout = *checked;
                            cx.notify();
                        })))))
                .child(self.card().flex_1().min_w_0().child(title("onboarding.policy"))
                    .when(self.has_setup_landing_policy(), |card| card.child(quiet("onboarding.policy_detail"))
                        .child(quiet(if self.policy_confirmed { "onboarding.policy_confirmed" } else { "foundation.landing_pending" })))
                    .when(!self.has_setup_landing_policy(), |card| card.child(quiet("setup.no_landing_evidence")))))
            .child(self.card().child(self.repository_cards(3, cx)));
        page.child(div().flex().flex_wrap().gap(look.length("item-gap"))
            .child(self.foundation_link(Page::AppSettings, cx)).child(self.foundation_link(Page::Pacing, cx)))
    }

    fn foundation_section(&self, page: Page, section: &str, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        let column = || div().flex().flex_col().gap(look.length("item-gap"));
        let quiet = |key| div().text_color(look.color("on-surface-variant")).child(words::get(key));
        match (page, section) {
            (Page::Projects, "project") => column().child(self.project.read(cx).value()).child(
                self.action("setup.project_settings", true, false, cx, |this, window, cx| this.go(Route::ProjectSettings, window, cx)))
                .child(self.project_documents_panel(cx)),
            (Page::Projects, _) => column().child(self.repository_cards(3, cx)),
            (Page::Design, "palette") => div().flex().flex_wrap().gap(look.length("item-gap"))
                .children(["surface", "surface-container", "primary", "secondary", "success", "warning", "error"]
                    .into_iter().map(|token| crate::chartroom::list_row(look)
                        .child(div().size(look.length("glyph-size")).rounded(look.length("pill-radius")).bg(look.color(token))
                            .border(look.length("hairline")).border_color(look.color("outline-variant")))
                        .child(div().font_family("Fragment Mono").child(token)))),
            (Page::Design, _) => column().child(quiet("foundation.control_specimen"))
                .child(self.foundation_link(Page::Shortcuts, cx)).child(self.foundation_link(Page::AppSettings, cx)),
            (Page::Plugins, "tool") => column().child(quiet("foundation.artifact_tool_detail"))
                .child(self.action("foundation.run_artifact_tool", true, false, cx, |this, _, cx| {
                    this.foundation_pages.plugin_checked = true;
                    cx.notify();
                })),
            (Page::Plugins, _) => {
                let found = self.voyage.as_ref().is_some_and(Voyage::crew_finished);
                let checked = self.foundation_pages.plugin_checked;
                column().child(quiet(if !checked { "foundation.tool_pending" } else if found { "foundation.tool_found" }
                    else { "artifacts.empty" }))
                    .when(checked && found, |card| card.child(self.action("artifacts.open_log", true, false, cx,
                        |this, window, cx| this.go(Route::CheckLog, window, cx))))
            }
            (Page::Pacing, "budget") => column().child(quiet("foundation.fixture_budget")),
            (Page::Pacing, _) => column().child(self.action("crew.title", true, false, cx,
                |this, window, cx| this.go(Route::Crew, window, cx))),
            (Page::Notifications, "activity") => column().child(quiet(if self.voyage.as_ref().is_some_and(Voyage::sitting_ready) {
                "inbox.sitting_ready"
            } else { "inbox.empty" })),
            (Page::Notifications, _) => column().child(self.action("inbox.title", true, false, cx,
                |this, window, cx| this.go(Route::Inbox, window, cx))),
            (Page::AppSettings, "appearance") => column().child(quiet("foundation.theme_preview"))
                .children(core::iter::once((None, words::get("foundation.chartroom")))
                    .chain(crate::look::catalogue().iter()
                        .filter(|theme| matches!(theme.id.as_str(), "catalogue:nord" | "catalogue:nord-light"))
                        .map(|theme| (Some(theme.id.as_str()), theme.title.as_str())))
                    .map(|(id, name)| {
                        let selected = self.preview_theme.as_deref() == id;
                        let label = if selected { format!("{} · {}", name, words::get("foundation.selected_theme")) } else { name.to_owned() };
                        Button::new(id.unwrap_or("chartroom")).label(label)
                            .selected(selected).on_click(cx.listener(move |this, _, _, cx| {
                                this.select_preview_theme(id, cx);
                            }))
                    })),
            (Page::AppSettings, _) => column()
                .child(self.action(if cx.reduce_motion() { "setup.motion_on" } else { "setup.motion_off" }, true, false, cx,
                    |_, _, cx| { let reduce = cx.reduce_motion(); cx.set_reduce_motion(!reduce); cx.notify(); }))
                .child(self.foundation_link(Page::Shortcuts, cx))
                .child(self.action("setup.project_settings", true, false, cx, |this, window, cx| this.go(Route::ProjectSettings, window, cx))),
            (Page::Shortcuts, "navigation") => column().children([
                ("onboarding.back", "⌘["), ("onboarding.forward", "⌘]"), ("foundation.app_settings", "⌘,"),
            ].into_iter().map(|(action, keys)| crate::chartroom::list_row(look).justify_between()
                .child(words::get(action)).child(div().font_family("Fragment Mono").child(keys)))),
            (Page::Shortcuts, _) => column().child(crate::chartroom::list_row(look).justify_between()
                .child(words::get("foundation.customize_layout"))
                .child(div().font_family("Fragment Mono").child("⌘⇧P"))).child(quiet("foundation.uses_preview_keys")),
        }
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn workspace_rail_disclosure_supports_keyboard_navigation(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| this.open_home(window, cx)));
        cx.run_until_parked();
        let bounds = |cx: &mut gpui::VisualTestContext, name| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).map(|part| part.bounds.center())
        });
        assert!(bounds(cx, "Design").is_none());
        let more = bounds(cx, "More places").expect("the rail disclosure");
        cx.simulate_click(more, gpui::Modifiers::none());
        cx.run_until_parked();
        assert!(bounds(cx, "Design").is_some());
        cx.simulate_keystrokes("space");
        cx.run_until_parked();
        assert!(bounds(cx, "Design").is_none());
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(bounds(cx, "Design").is_some());
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Artifacts));
    }

    #[gpui::test]
    fn workspace_places_can_be_reordered_by_pointer(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| this.open_home(window, cx)));
        cx.run_until_parked();
        let bounds = |cx: &mut gpui::VisualTestContext, name| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name)
                .expect("visible place").bounds
        });
        let home = bounds(cx, "Home");
        let voyage = bounds(cx, "Voyages");
        let start = voyage.center();
        let drop = gpui::point(home.center().x, home.top() - gpui::px(1.));
        let bare = gpui::Modifiers::none();
        cx.simulate_mouse_down(start, gpui::MouseButton::Left, bare);
        cx.simulate_mouse_move(start + gpui::point(gpui::px(0.), gpui::px(-10.)), gpui::MouseButton::Left, bare);
        cx.run_until_parked();
        cx.simulate_mouse_move(drop, gpui::MouseButton::Left, bare);
        cx.simulate_mouse_up(drop, gpui::MouseButton::Left, bare);
        cx.run_until_parked();
        assert!(bounds(cx, "Voyages").top() < bounds(cx, "Home").top());
    }

    #[gpui::test]
    fn workspace_shortcuts_preserve_layout_and_restore_focus(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            navigation::bind(cx);
        });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| this.open_home(window, cx)));
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-,");
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(*view.read(cx).route.current(), Route::Foundation(Page::AppSettings)));

        cx.simulate_keystrokes("cmd-shift-p");
        cx.run_until_parked();
        let previous = cx.update(|window, cx| {
            let controls = view.read(cx).foundation_pages.controls.as_ref().expect("page layout controls");
            assert!(controls.focus.is_focused(window));
            controls.return_to.clone()
        });
        cx.simulate_keystrokes("cmd-]");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).foundation_pages.controls.is_some()));
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        cx.update(|window, cx| {
            assert!(view.read(cx).foundation_pages.controls.is_none());
            assert!(previous.is_focused(window));
            view.update(cx, |this, cx| {
                this.update_foundation_layout(Page::AppSettings, |layout| layout.toggle_visibility("preferences"), cx);
            });
        });
        cx.simulate_keystrokes("cmd-[ cmd-]");
        cx.run_until_parked();
        cx.update(|_, cx| {
            let this = view.read(cx);
            assert_eq!(*this.route.current(), Route::Foundation(Page::AppSettings));
            assert!(this.foundation_pages.layouts[&Page::AppSettings].hidden("preferences"));
        });
    }
}
