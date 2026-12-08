use std::sync::Arc;

use gpui::{div, img, prelude::*, Context, Div, Entity, FocusHandle, KeyDownEvent, Role, Image, MouseDownEvent, Point, Window};
use gpui_component::{input::{Input, InputState}, switch::Switch};

use super::{words, Onboarding, Route};

#[derive(Clone)]
pub(super) struct Target {
    pub(super) part: String,
    pub(super) label: String,
}

pub(super) struct ReportDraft {
    target: Target,
    note: Entity<InputState>,
    screenshot: Option<Arc<Image>>,
    project_context: bool,
    project: String,
    voyage: Option<String>,
    return_focus: Option<FocusHandle>,
}

pub(super) struct ReportReceipt {
    pub(super) target: Target,
    note: String,
    screenshot: Option<Arc<Image>>,
    pub(super) project: Option<String>,
    voyage: Option<String>,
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
            ), target));
            cx.notify();
        }
    }

    pub(super) fn report_menu(&self, cx: &mut Context<Self>) -> Option<Div> {
        let (Point { x, y }, target) = self.report_menu.as_ref()?;
        let target = target.clone();
        Some(self.card().absolute().left(*x).top(*y)
            .child(self.action("report.open", true, false, cx, move |this, window, cx| {
                this.open_report(target.clone(), window, cx);
            })))
    }

    pub(super) fn open_report(&mut self, target: Option<Target>, window: &mut Window, cx: &mut Context<Self>) {
        let target = target.unwrap_or_else(|| Target {
            part: format!("screen.{:?}", self.route.current()),
            label: words::get("report.current_screen").to_owned(),
        });
        let screenshot = screenshot(window);
        self.report_menu = None;
        let return_focus = window.focused(cx);
        let note = cx.new(|cx| InputState::new(window, cx));
        gpui::Focusable::focus_handle(note.read(cx), cx).focus(window, cx);
        self.report = Some(ReportDraft {
            target, screenshot, project_context: false, note, return_focus,
            project: self.project.read(cx).value().to_string(),
            voyage: self.voyage.as_ref().map(|voyage| voyage.request.clone()),
        });
        cx.notify();
    }

    fn cancel_report(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(focus) = self.report.take().and_then(|draft| draft.return_focus) {
            focus.focus(window, cx);
        }
        cx.notify();
    }

    pub(super) fn report_preview(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let draft = self.report.as_ref()?;
        let look = &self.look;
        Some(super::labelled(div().id("report.preview").absolute().inset_0().occlude().tab_group()
            .flex().items_center().justify_center()
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    this.cancel_report(window, cx);
                    cx.stop_propagation();
                }
            }))
            .bg(look.color("surface-dim").opacity(0.86))
            .child(self.card().w(look.length("report-width")).max_w_full()
                .text_color(look.color("on-surface"))
                .child(div().text_size(look.length("title-text")).font_weight(look.weight("title-weight"))
                    .child(words::get("report.title")))
                .child(draft.target.label.clone())
                .child(draft.target.part.clone())
                .child(words::get("report.destination"))
                .child(words::get("report.note"))
                .child(Input::new(&draft.note))
                .child(Switch::new("report.context").label(words::get("report.attach_context"))
                    .checked(draft.project_context).on_change(cx.listener(|this, checked: &bool, _, cx| {
                        if let Some(draft) = &mut this.report {
                            draft.project_context = *checked;
                            cx.notify();
                        }
                    })))
                .when(draft.project_context, |card| card
                    .child(draft.project.clone())
                    .children(draft.voyage.clone())
                    .child(self.report_image(draft.screenshot.clone())))
                .child(div().flex().gap(look.length("item-gap"))
                    .child(self.action("report.cancel", true, false, cx, Self::cancel_report))
                    .child(self.action("report.save", true, true, cx, |this, window, cx| {
                        if let Some(draft) = this.report.take() {
                            this.reports.push(ReportReceipt {
                                target: draft.target,
                                note: draft.note.read(cx).value().to_string(),
                                screenshot: draft.screenshot.filter(|_| draft.project_context),
                                project: draft.project_context.then_some(draft.project),
                                voyage: draft.voyage.filter(|_| draft.project_context),
                            });
                            this.go(Route::AppCleanup, window, cx);
                        }
                    })))), Role::Dialog, words::get("report.title")))
    }

    fn report_image(&self, screenshot: Option<Arc<Image>>) -> Div {
        div().when_some(screenshot, |panel, picture| panel.child(img(picture).w_full()
            .h(self.look.length("report-shot-height")).object_fit(gpui::ObjectFit::Contain)))
    }

    pub(super) fn cleanup(&self, cx: &mut Context<Self>) -> Div {
        self.card().child(words::get("report.fixture"))
            .when(self.reports.is_empty(), |card| card.child(words::get("report.none")))
            .children(self.reports.iter().map(|report| self.card()
                .child(report.target.label.clone()).child(report.target.part.clone()).child(report.note.clone())
                .children(report.project.clone()).children(report.voyage.clone())
                .child(self.report_image(report.screenshot.clone()))))
            .child(self.action("report.open", true, false, cx, |this, window, cx| this.open_report(None, window, cx)))
    }
}


// A test platform window has no native framebuffer. The capture command
// exercises the production preview with the headless renderer.
#[cfg(test)]
fn screenshot(_: &Window) -> Option<Arc<Image>> {
    None
}

#[cfg(not(test))]
fn screenshot(window: &Window) -> Option<Arc<Image>> {
    let image = window.render_to_image().ok()?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    image.write_to(&mut bytes, image::ImageFormat::Png).ok()?;
    Some(Arc::new(Image::from_bytes(gpui::ImageFormat::Png, bytes.into_inner())))
}
