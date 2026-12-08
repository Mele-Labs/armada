//! App-side event boundary. Local update discovery and fixtures are producers today.

use std::time::Duration;

use gpui::{div, prelude::*, Context, Div, Task};
use smol::channel::Receiver;

use super::{words, Onboarding, Route};
use crate::preview_update::Status;

pub(super) enum Event {
    UpdateStatus(Status),
    FixtureCheckPassed,
}

#[derive(Default)]
pub(super) struct Toast {
    visible: bool,
    expiry: Option<Task<()>>,
}

impl Onboarding {
    pub(super) fn receive_events(&mut self, events: Receiver<Event>, cx: &mut Context<Self>) {
        cx.spawn(async move |view, cx| {
            while let Ok(event) = events.recv().await {
                if view.update(cx, |this, cx| this.handle_event(event, cx)).is_err() {
                    break;
                }
            }
        }).detach();
    }

    fn handle_event(&mut self, event: Event, cx: &mut Context<Self>) {
        match event {
            Event::UpdateStatus(status) if self.update_status != status => {
                self.update_status = status;
                self.refresh_update_entry(cx);
            }
            Event::UpdateStatus(_) => return,
            Event::FixtureCheckPassed => {
                let Some(voyage) = self.voyage.as_mut() else { return };
                voyage.review_check_passed = true;
                self.fixture_check = None;
                self.toast.visible = true;
                self.toast.expiry = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(Duration::from_secs(6)).await;
                    let _ = view.update(cx, |this, cx| {
                        this.toast.visible = false;
                        cx.notify();
                    });
                }));
            }
        }
        cx.notify();
    }

    pub(super) fn retry_fixture_check(&mut self, cx: &mut Context<Self>) {
        if self.fixture_check.is_some() {
            return;
        }
        let sender = self.events.clone();
        let executor = cx.background_executor().clone();
        self.fixture_check = Some(cx.background_executor().spawn(async move {
            executor.timer(Duration::from_millis(400)).await;
            let _ = sender.send(Event::FixtureCheckPassed).await;
        }));
        cx.notify();
    }

    pub(super) fn toast(&self, cx: &mut Context<Self>) -> Option<Div> {
        self.toast.visible.then(|| {
            self.card().absolute().bottom(self.look.length("shell-padding"))
                .right(self.look.length("shell-padding"))
                .text_color(self.look.color("on-surface"))
                .child(words::get("inbox.sitting_ready"))
                .child(div().flex().gap(self.look.length("item-gap"))
                    .child(self.action("toast.open_sitting", true, true, cx, |this, window, cx| {
                        this.dismiss_toast(cx);
                        this.go(Route::Review, window, cx);
                    }))
                    .child(self.action("toast.dismiss", true, false, cx, |this, _, cx| this.dismiss_toast(cx))))
        })
    }

    pub(super) fn dismiss_toast(&mut self, cx: &mut Context<Self>) {
        self.toast = Toast::default();
        cx.notify();
    }
}
