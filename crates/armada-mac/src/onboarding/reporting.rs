use std::sync::Arc;

use gpui::{div, img, prelude::*, Context, Div, Entity, FocusHandle, KeyDownEvent, Role, Image, MouseDownEvent, Point, Window};
use gpui_component::{button::{Button, ButtonVariants}, input::{Textarea, TextareaState}, switch::Switch};

use gpui_component::menu::{DropdownMenu, PopupMenuItem};

use super::{words, Onboarding, Route};

#[derive(Clone)]
pub(super) struct Target {
    pub(super) part: String,
    pub(super) label: String,
}

#[derive(Clone)]
struct ReportCapture {
    image: Arc<Image>,
    aspect_ratio: f32,
}

pub(super) struct ReportDraft {
    target: Target,
    note: Entity<TextareaState>,
    screenshot: Option<ReportCapture>,
    include_screenshot: bool,
    project_context: bool,
    project: String,
    voyage: Option<String>,
    return_focus: Option<FocusHandle>,
    dialog_focus: FocusHandle,
    save_focus: FocusHandle,
}

#[cfg(test)]
impl ReportDraft {
    pub(super) fn contains_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.dialog_focus.contains_focused(window, cx)
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ReportStatus { Waiting, Resolved, Reopened }

impl ReportStatus {
    fn label(self) -> &'static str {
        words::get(match self {
            Self::Waiting => "report.waiting",
            Self::Resolved => "report.resolved",
            Self::Reopened => "report.reopened",
        })
    }
}

pub(super) struct ReportDetail {
    index: usize,
    focus: FocusHandle,
    reason: Option<&'static str>,
}

pub(super) struct ReportReceipt {
    row_focus: FocusHandle,
    resolution: Option<String>,
    reopen_reason: Option<&'static str>,
    status: ReportStatus,
    pub(super) target: Target,
    note: String,
    screenshot: Option<ReportCapture>,
    pub(super) project: Option<String>,
    voyage: Option<String>,
}

pub(super) fn audit_reports(cx: &gpui::App) -> Vec<ReportReceipt> {
    #[derive(serde::Deserialize)]
    struct Queue { reports: Vec<Report> }
    #[derive(serde::Deserialize)]
    struct Report {
        title: String,
        screen: String,
        note: String,
        resolution: Option<String>,
        #[serde(default)]
        reopened: bool,
    }

    let queue: Queue = ipc::decode("App cleanup audit fixture", include_bytes!("../../design/fixtures/debug/reports.json"))
        .expect("valid App cleanup audit fixture");
    queue.reports.into_iter().map(|report| ReportReceipt {
        row_focus: cx.focus_handle(),
        status: if report.reopened { ReportStatus::Reopened } else if report.resolution.is_some() {
            ReportStatus::Resolved
        } else { ReportStatus::Waiting },
        resolution: report.resolution, reopen_reason: None,
        target: Target { part: report.screen, label: report.title },
        note: report.note, screenshot: None, project: None, voyage: None,
    }).collect()
}

#[cfg(test)]
impl ReportDraft {
    pub(super) fn target_part(&self) -> &str {
        &self.target.part
    }

    pub(super) fn set_test_screenshot(&mut self) {
        self.screenshot = Some(ReportCapture {
            image: Arc::new(Image::from_bytes(gpui::ImageFormat::Jpeg,
                include_bytes!("../../design/flagship-formation.jpeg").to_vec())),
            aspect_ratio: 1.,
        });
    }
}

#[cfg(test)]
impl ReportReceipt {
    pub(super) fn has_screenshot(&self) -> bool {
        self.screenshot.is_some()
    }
}

impl Onboarding {
    pub(super) fn show_report_menu(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.show_part_report_menu(event.position, None, window, cx);
    }

    pub(super) fn show_part_report_menu(
        &mut self, position: Point<gpui::Pixels>, target: Option<Target>, window: &mut Window, cx: &mut Context<Self>,
    ) {
        if self.report.is_none() {
            let viewport = window.viewport_size();
            self.report_menu = Some((gpui::point(
                position.x.min(viewport.width - self.look.length("report-menu-width")),
                position.y.min(viewport.height - self.look.length("report-menu-height")),
            ), target, window.focused(cx)));
            self.report_menu_focus.focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn report_menu(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (Point { x, y }, target, _) = self.report_menu.as_ref()?;
        let target = target.clone();
        let label = words::get("inspector.report");
        let button = gpui_component::button::Button::new("part.report")
            .ghost().h(self.look.length("inspector-action-height")).accessibility_label(label)
            .text_color(self.look.color("error"))
            .child(div().flex().items_center().gap(self.look.length("nav-row-vertical"))
                .text_size(self.look.length("label-text"))
                .child(gpui::svg().path(crate::assets::icon_path("flag"))
                    .size(self.look.length("glyph-size")).text_color(self.look.color("error")))
                .child(label))
            .on_click(cx.listener(move |this, _, window, cx| this.open_report(target.clone(), window, cx)));
        Some(crate::chartroom::inspector_toolbar(&self.look).id("part.report-menu").absolute().left(*x).top(*y)
            .track_focus(&self.report_menu_focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_report_menu(window, cx);
                    cx.stop_propagation();
                }
            }))
            .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                if event.button == gpui::MouseButton::Left {
                    this.close_report_menu(window, cx);
                }
            }))
            .child(crate::labels::labelled(div().id("part.report-label").child(button), gpui::Role::Button, label)))
    }

    fn close_report_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((_, _, focus)) = self.report_menu.take() {
            focus.unwrap_or_else(|| self.focus.clone()).focus(window, cx);
            cx.notify();
        }
    }

    pub(super) fn open_report(&mut self, target: Option<Target>, window: &mut Window, cx: &mut Context<Self>) {
        let target = target.unwrap_or_else(|| Target {
            part: format!("screen.{:?}", self.route.current()),
            label: words::get("report.current_screen").to_owned(),
        });
        let screenshot = screenshot(window);
        let return_focus = self.report_menu.take().and_then(|(_, _, focus)| focus)
            .or_else(|| window.focused(cx));
        let note = cx.new(|cx| TextareaState::new(window, cx).placeholder(words::get("report.note_placeholder")));
        gpui::Focusable::focus_handle(note.read(cx), cx).focus(window, cx);
        self.report = Some(ReportDraft {
            target, screenshot, include_screenshot: true, project_context: false, note, return_focus,
            dialog_focus: cx.focus_handle(), save_focus: cx.focus_handle(),
            project: self.project.read(cx).value().to_string(),
            voyage: self.voyage.as_ref().map(|voyage| voyage.title.clone()),
        });
        cx.notify();
    }

    fn cancel_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.report.take().and_then(|draft| draft.return_focus) {
            focus.focus(window, cx);
        }
        cx.notify();
    }

    fn save_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(draft) = self.report.take() {
            self.reports.push(ReportReceipt {
                row_focus: cx.focus_handle(),
                status: ReportStatus::Waiting, resolution: None, reopen_reason: None,
                target: draft.target,
                note: draft.note.read(cx).value().to_string(),
                screenshot: draft.screenshot.filter(|_| draft.include_screenshot),
                project: draft.project_context.then_some(draft.project),
                voyage: draft.voyage.filter(|_| draft.project_context),
            });
            self.report_filter = None;
            self.report_query.update(cx, |input, cx| input.set_value("", window, cx));
            self.go(Route::AppCleanup, window, cx);
        }
    }

    pub(super) fn report_preview(&self, window: &Window, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let draft = self.report.as_ref()?;
        let look = &self.look;
        let compact = window.viewport_size().width < look.length("report-split-min");
        let dialog_width = window.viewport_size().width.min(look.length("report-width"));
        let inner_width = dialog_width - (look.length("panel-gap") + look.length("card-padding")) * 2.;
        let preview_width = if compact { inner_width } else { (inner_width - look.length("panel-gap")) / 2. };
        let details = div().when(!compact, |column| column.flex_1()).min_w_0().flex().flex_col().gap(look.length("rail-padding"))
            .child(div().font_weight(look.weight("title-weight")).child(words::get("report.details")))
            .child(crate::chartroom::list_row(look).items_start().flex_col()
                .child(draft.target.label.clone())
                .child(div().font_family("Fragment Mono").text_size(look.length("label-text"))
                    .text_color(look.color("on-surface-variant")).child(draft.target.part.clone()))
                .child(div().text_color(look.color("on-surface-variant")).child(words::get("report.destination")))
                .child(div().text_color(look.color("on-surface-variant")).child(words::get("report.fixture"))))
            .child(div().flex().flex_col().gap(look.length("caption-gap"))
                .child(words::get("report.note"))
                .child(super::labelled(div().id("report.notes-label")
                    .child(Textarea::new(&draft.note).h(look.length("report-note-height"))),
                    Role::TextInput, words::get("report.note"))))
            .child(Switch::new("report.context").label(words::get("report.attach_context")).color(look.color("primary"))
                .checked(draft.project_context).on_change(cx.listener(|this, checked: &bool, _, cx| {
                    if let Some(draft) = &mut this.report {
                        draft.project_context = *checked;
                        cx.notify();
                    }
                })))
            .when(draft.project_context, |column| column.child(div().flex().flex_col()
                .child(draft.project.clone()).children(draft.voyage.clone())));
        let screenshot = super::labelled(div().id("report.screenshot-label")
            .child(Switch::new("report.screenshot-switch").label(words::get("report.include_screenshot"))
                .color(look.color("primary"))
                .checked(draft.include_screenshot)
                .on_change(cx.listener(|this, checked: &bool, _, cx| this.set_report_screenshot(*checked, cx)))),
            Role::Switch, words::get("report.include_screenshot"));
        let preview = div().when(!compact, |column| column.flex_1()).min_w_0().flex().flex_col().gap(look.length("rail-padding"))
            .child(div().flex().flex_wrap().items_center().justify_between().gap(look.length("item-gap"))
                .child(div().font_weight(look.weight("title-weight")).child(words::get("report.screenshot")))
                .child(screenshot))
            .child(div().bg(look.color("surface-dim")).border(look.length("hairline"))
                .border_color(look.color("outline-variant")).rounded(look.length("item-radius"))
                .h(look.length("report-shot-height"))
                .when(draft.include_screenshot, |panel| panel.children(draft.screenshot.as_ref().map(|capture| {
                    let height = look.length("report-shot-height") - look.length("item-gap") * 2.;
                    let width = (height * capture.aspect_ratio).min(preview_width - look.length("item-gap") * 2.);
                    div().size_full().flex().items_center().justify_center()
                        .child(img(capture.image.clone()).flex_none().w(width).h(width / capture.aspect_ratio)
                            .object_fit(gpui::ObjectFit::Contain))
                })))
                .when(!draft.include_screenshot || draft.screenshot.is_none(), |panel| panel
                    .flex().items_center().justify_center().text_color(look.color("on-surface-variant"))
                    .child(words::get(if draft.include_screenshot { "report.screenshot_unavailable" }
                        else { "report.screenshot_off" }))));
        Some(super::labelled(div().id("report.preview").absolute().inset_0().occlude().tab_group().track_focus(&draft.dialog_focus)
            .flex().items_center().justify_center()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.cancel_report(window, cx);
                    cx.stop_propagation();
                }
                if event.keystroke.key == "tab" {
                    if let Some(draft) = &this.report {
                        if event.keystroke.modifiers.shift {
                            window.focus_prev(cx);
                            if !draft.dialog_focus.contains_focused(window, cx) {
                                draft.save_focus.focus(window, cx);
                            }
                        } else {
                            window.focus_next(cx);
                            if !draft.dialog_focus.contains_focused(window, cx) {
                                gpui::Focusable::focus_handle(draft.note.read(cx), cx).focus(window, cx);
                            }
                        }
                    }
                    window.prevent_default();
                    cx.stop_propagation();
                }
            }))
            .bg(look.color("surface-dim").opacity(0.86))
            .child(div().p(look.length("panel-gap")).w(look.length("report-width")).max_w_full()
                .max_h(window.viewport_size().height).flex().flex_col()
                .child(self.card().id("report.dialog-surface").overflow_y_scroll()
                    .text_color(look.color("on-surface"))
                    .child(div().text_size(look.length("title-text")).font_weight(look.weight("title-weight"))
                        .child(words::get("report.title")))
                    .child(div().flex().gap(look.length("panel-gap")).items_start()
                        .when(compact, |row| row.flex_col().items_stretch())
                        .child(details).child(preview))
                    .child(div().flex().justify_end().gap(look.length("item-gap"))
                        .border_t(look.length("hairline")).border_color(look.color("outline-variant"))
                        .pt(look.length("rail-padding"))
                        .child(self.action("report.cancel", true, false, cx, Self::cancel_report))
                        .child(super::labelled(div().id("report.save-label").child(
                            Button::new("report.save").primary().bg(look.color("primary"))
                                .text_color(look.color("on-primary")).track_focus(&draft.save_focus)
                                .label(words::get("report.save"))
                                .on_click(cx.listener(|this, _, window, cx| this.save_report(window, cx)))),
                            Role::Button, words::get("report.save")))))),
            Role::Dialog, words::get("report.title")))
    }

    pub(super) fn set_report_screenshot(&mut self, include: bool, cx: &mut Context<Self>) {
        if let Some(draft) = &mut self.report {
            draft.include_screenshot = include;
            cx.notify();
        }
    }

    fn report_image(&self, screenshot: Option<&ReportCapture>) -> Div {
        div().when_some(screenshot, |panel, capture| panel.child(img(capture.image.clone()).w_full()
            .h(self.look.length("report-shot-height")).object_fit(gpui::ObjectFit::Contain)))
    }

    fn reopen_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(detail) = &self.report_detail else { return; };
        let Some(reason) = detail.reason else { return; };
        let Some(report) = self.reports.get_mut(detail.index) else { return; };
        if report.status == ReportStatus::Resolved {
            report.status = ReportStatus::Reopened;
            report.reopen_reason = Some(reason);
            self.close_report_detail(window, cx);
        }
    }

    fn open_report_detail(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let focus = cx.focus_handle();
        focus.focus(window, cx);
        self.report_detail = Some(ReportDetail { index, focus, reason: None });
        cx.notify();
    }

    fn close_report_detail(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(detail) = self.report_detail.take() else { return; };
        if let Some(row) = self.reports.get(detail.index)
            .filter(|row| self.report_filter.is_none_or(|status| row.status == status)) {
            row.row_focus.focus(window, cx);
        } else {
            gpui::Focusable::focus_handle(self.report_query.read(cx), cx).focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn report_detail_dialog(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let detail = self.report_detail.as_ref()?;
        let report = self.reports.get(detail.index)?;
        let body = self.card().id("report.detail-content").occlude().overflow_y_scroll()
            .w(gpui::relative(0.9)).max_w(self.look.length("session-dialog-width")).max_h(gpui::relative(0.8))
            .child(div().text_size(self.look.length("title-text")).child(report.target.label.clone()))
            .child(format!("{} · {}", report.status.label(), report.target.part))
            .child(report.note.clone()).children(report.project.clone()).children(report.voyage.clone())
            .children(report.resolution.clone())
            .children(report.reopen_reason.map(words::get))
            .child(self.report_image(report.screenshot.as_ref()))
            .when(report.status == ReportStatus::Resolved, |body| {
                let view = cx.entity().downgrade();
                let selected = detail.reason;
                let selector = Button::new("report.select-reason").label(words::get(selected.unwrap_or("report.choose_reason")))
                    .accessibility_label(words::get("report.why_unresolved"))
                    .dropdown_menu(move |menu, _, _| {
                        ["report.unexpected", "report.show_takes", "report.cleanup_needed", "report.design_mismatch"]
                            .into_iter().fold(menu, |menu, reason| {
                                let view = view.clone();
                                menu.item(PopupMenuItem::new(words::get(reason)).checked(selected == Some(reason))
                                    .on_click(move |_, _, cx| { let _ = view.update(cx, |this, cx| {
                                        if let Some(detail) = &mut this.report_detail { detail.reason = Some(reason); }
                                        cx.notify();
                                    }); }))
                            })
                    });
                body.child(div().flex().flex_wrap().gap(self.look.length("item-gap")).child(super::labelled(div().id("report.reason-label").child(selector), Role::Button, words::get("report.why_unresolved")))
                    .child(self.action("report.mark_unresolved", selected.is_some(), false, cx, Self::reopen_report)))
            })
            .child(self.action("report.close_session", true, false, cx, Self::close_report_detail));
        Some(super::labelled(div().id("report.detail-dialog").absolute().inset_0().occlude().tab_group()
            .track_focus(&detail.focus).bg(self.look.color("dialog-backdrop")).flex().items_center().justify_center()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.close_report_detail(window, cx);
                    cx.stop_propagation();
                }
            }))
            .child(div().id("report.detail-backdrop").absolute().inset_0()
                .on_click(cx.listener(|this, _, window, cx| { this.close_report_detail(window, cx); cx.stop_propagation(); })))
            .child(body), Role::Dialog, report.target.label.clone()))
    }

    pub(super) fn cleanup(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let query = self.report_query.read(cx).value().trim().to_lowercase();
        let selection = self.report_filter;
        let view = cx.entity().downgrade();
        let status_label = |status: Option<ReportStatus>| status.map_or(words::get("report.all_statuses"), ReportStatus::label);
        let narrow = window.viewport_size().width < self.look.length("report-filter-breakpoint");
        let height = self.look.length("report-filter-height");
        let status_menu = Button::new("report.status-filter").h(height)
            .accessibility_label(format!("{}: {}", words::get("report.status"), status_label(selection)))
            .child(div().flex().items_center().gap(self.look.length("item-gap"))
                .child(status_label(selection)).child(gpui::svg().path(crate::assets::icon_path("chevron-down"))
                    .size(self.look.length("page-glyph-size")).text_color(self.look.color("on-surface-variant"))))
            .dropdown_menu(move |menu, _, _| {
                [None, Some(ReportStatus::Waiting), Some(ReportStatus::Resolved), Some(ReportStatus::Reopened)]
                    .into_iter().fold(menu, |menu, status| {
                        let view = view.clone();
                        menu.item(PopupMenuItem::new(status_label(status)).checked(status == selection)
                            .on_click(move |_, _, cx| { let _ = view.update(cx, |this, cx| {
                                this.report_filter = status;
                                cx.notify();
                            }); }))
                    })
            });
        let mut matches = self.reports.iter().enumerate().filter(|(_, report)| {
            selection.is_none_or(|status| report.status == status) && (query.is_empty() || [report.target.label.as_str(), &report.target.part, &report.note]
                .iter().any(|text| text.to_lowercase().contains(&query)))
        }).peekable();
        let no_matches = matches.peek().is_none() && !self.reports.is_empty();
        div().flex().flex_col().gap(self.look.length("item-gap")).child(div().flex().flex_wrap().items_center().gap(self.look.length("session-row-padding"))
            .child(super::labelled(div().id("report.search-field").w(self.look.length("report-search-width")).when(narrow, |field| field.w_full())
                .child(gpui_component::input::Input::new(&self.report_query).h(height)), Role::TextInput, words::get("report.search")))
            .child(super::labelled(div().id("report.status-label").child(status_menu), Role::Button, words::get("report.status"))))
            .when(no_matches, |card| card.child(words::get("report.no_matches")))
            .when(self.reports.is_empty(), |card| card.child(words::get("report.none")))
            .children(matches.map(|(index, report)| {
                let look = &self.look;
                let thumbnail = div().w(look.length("report-thumb-width")).h(look.length("report-thumb-height"))
                    .flex_shrink_0().flex().items_center().justify_center().bg(look.color("surface-dim"));
                let thumbnail = match &report.screenshot {
                    Some(shot) => thumbnail.child(img(shot.image.clone()).size_full().object_fit(gpui::ObjectFit::Contain)),
                    None => thumbnail.child(gpui::svg().path(crate::assets::icon_path("file-text")).size(look.length("mark-size")).text_color(look.color("on-surface-variant"))),
                };
                let row = crate::chartroom::list_row(look).w_full().bg(gpui::transparent_black())
                    .p(look.length("session-row-padding")).child(thumbnail)
                    .child(div().flex_1().min_w_0().flex().flex_col().items_stretch().whitespace_normal()
                        .child(div().font_weight(look.weight("title-weight")).child(report.target.label.clone()))
                        .child(div().text_size(look.length("small-text")).text_color(look.color("on-surface-variant"))
                            .child(report.note.chars().take(120).collect::<String>())))
                    .child(div().flex_shrink_0().rounded(look.length("status-pill-radius")).px(look.length("item-gap")).text_size(look.length("label-text")).bg(look.color("surface-container-high"))
                        .child(report.status.label()));
                let button = Button::new(("report.receipt", index)).ghost().w_full().h_auto().p(gpui::Pixels::ZERO)
                    .track_focus(&report.row_focus).accessibility_label(report.target.label.clone())
                    .child(row).on_click(cx.listener(move |this, _, window, cx| this.open_report_detail(index, window, cx)));
                super::labelled(div().id(("report.row", index)).child(button)
                    .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                        if matches!(event.keystroke.key.as_str(), "enter" | "space") && event.keystroke.modifiers == gpui::Modifiers::none() {
                            this.open_report_detail(index, window, cx);
                            window.prevent_default();
                            cx.stop_propagation();
                        }
                    })), Role::Button, report.target.label.clone())
            }))
            .child(self.action("report.open", true, false, cx, |this, window, cx| this.open_report(None, window, cx)))
    }
}


// A test platform window has no native framebuffer. The capture command
// exercises the production preview with the headless renderer.
#[cfg(test)]
fn screenshot(_: &Window) -> Option<ReportCapture> {
    None
}

#[cfg(not(test))]
fn screenshot(window: &Window) -> Option<ReportCapture> {
    let image = window.render_to_image().ok()?;
    let aspect_ratio = image.width() as f32 / image.height() as f32;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(ReportCapture { image: Arc::new(Image::from_bytes(gpui::ImageFormat::Png, bytes.into_inner())), aspect_ratio })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui::test]
    fn status_menu_filters_the_searched_queue(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            super::super::audit_capture::screen("app-cleanup-queue").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        let find = |cx: &mut gpui::VisualTestContext, role, label: &str| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, label)
                .map(|entry| entry.bounds.center())
        });
        let trigger = find(cx, Role::Button, words::get("report.status")).unwrap();
        cx.simulate_click(trigger, gpui::Modifiers::none());
        cx.run_until_parked();
        cx.simulate_keystrokes("down down enter");
        cx.run_until_parked();
        cx.update(|_, cx| assert!(view.read(cx).report_filter == Some(ReportStatus::Waiting)));
        assert!(find(cx, Role::Button, "Repository scope").is_some());
        assert!(find(cx, Role::Button, "Voyage history").is_none());
        let search = find(cx, Role::TextInput, words::get("report.search")).unwrap();
        cx.simulate_click(search, gpui::Modifiers::none());
        cx.simulate_input("keyboard");
        cx.run_until_parked();
        assert!(find(cx, Role::Button, "Repository scope").is_none());
        assert!(find(cx, Role::Button, "Voyage history").is_none());
    }

    #[gpui::test]
    fn typing_a_report_note_filters_the_queue_and_clearing_restores_it(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            super::super::audit_capture::screen("app-cleanup-queue").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        let find = |cx: &mut gpui::VisualTestContext, role, label: &str| cx.update(|window, cx| {
            cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, label)
                .map(|entry| entry.bounds.center())
        });
        let search = find(cx, Role::TextInput, words::get("report.search")).unwrap();
        cx.simulate_click(search, gpui::Modifiers::none());
        cx.simulate_input("KEYBOARD FOCUS");
        cx.run_until_parked();
        assert!(find(cx, Role::Button, "Voyage history").is_some());
        assert!(find(cx, Role::Button, "Repository scope").is_none());
        assert!(find(cx, Role::Button, "Rail resize handle").is_none());
        cx.simulate_keystrokes("cmd-a backspace");
        cx.run_until_parked();
        assert!(find(cx, Role::Button, "Repository scope").is_some());
        assert!(find(cx, Role::Button, "Rail resize handle").is_some());
    }

    #[gpui::test]
    fn keyboard_reopens_the_report_that_was_dismissed(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            super::super::audit_capture::screen("app-cleanup-queue").unwrap().prepare(this, window, cx);
            this.reports[1].row_focus.focus(window, cx);
        }));
        cx.run_until_parked();
        for key in ["space", "enter"] {
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            cx.update(|_, cx| assert_eq!(view.read(cx).report_detail.as_ref().map(|detail| detail.index), Some(1)));
            cx.simulate_keystrokes("escape");
            cx.run_until_parked();
            cx.update(|window, cx| assert!(view.read(cx).reports[1].row_focus.is_focused(window)));
        }
    }

    #[gpui::test]
    fn reopen_a_resolved_report_from_its_dialog(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| { gpui_component::init(cx); cx.set_reduce_motion(true); });
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            super::super::audit_capture::screen("app-cleanup-queue").unwrap().prepare(this, window, cx);
        }));
        cx.run_until_parked();
        let click = |cx: &mut gpui::VisualTestContext, name: &str| {
            let point = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>()
                .find(window.window_handle().window_id(), Role::Button, name).unwrap().bounds.center());
            cx.simulate_click(point, gpui::Modifiers::none());
            cx.run_until_parked();
        };
        click(cx, "Voyage history");
        click(cx, words::get("report.why_unresolved"));
        cx.simulate_keystrokes("down enter");
        cx.run_until_parked();
        click(cx, words::get("report.mark_unresolved"));
        cx.update(|_, cx| {
            let state = view.read(cx);
            assert!(state.report_detail.is_none());
            assert!(state.reports[1].status == ReportStatus::Reopened);
            assert_eq!(state.reports[1].reopen_reason, Some("report.unexpected"));
            assert!(state.reports[1].resolution.is_some());
        });
    }

    #[gpui::test]
    fn reopening_keeps_the_resolution_and_requires_a_reason(cx: &mut gpui::TestAppContext) {
        cx.update(gpui_component::init);
        let (view, cx) = cx.add_window_view(Onboarding::new);
        cx.update(|window, cx| view.update(cx, |this, cx| {
            this.reports = audit_reports(cx);
            this.report_detail = Some(ReportDetail { index: 1, focus: cx.focus_handle(), reason: None });
            this.reopen_report(window, cx);
            assert!(this.reports[1].status == ReportStatus::Resolved);
            let resolution = this.reports[1].resolution.clone();
            this.report_detail.as_mut().unwrap().reason = Some("report.design_mismatch");
            this.reopen_report(window, cx);
            assert!(this.report_detail.is_none());
            assert!(this.reports[1].status == ReportStatus::Reopened);
            assert_eq!(this.reports[1].resolution, resolution);
            assert_eq!(this.reports[1].reopen_reason, Some("report.design_mismatch"));
        }));
    }
}
