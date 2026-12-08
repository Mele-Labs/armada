//! Standalone and Voyage-linked Skiff sessions for the workspace fixture.

use gpui::{div, prelude::*, Context, Div, Window};
use gpui_component::input::InputState;

use super::{words, Onboarding, Route, Skiff, SkiffKind};

impl Onboarding {
    pub(super) fn open_skiff(&mut self, kind: SkiffKind, window: &mut Window, cx: &mut Context<Self>) {
        self.skiffs.entry(kind).or_insert_with(|| {
            let draft = cx.new(|cx| InputState::new(window, cx));
            Skiff { draft, requests: Vec::new(), ended: false }
        });
        self.go(Route::Skiff(kind), window, cx);
    }

    pub(super) fn skiffs(&self, cx: &mut Context<Self>) -> Div {
        self.card()
            .when(!self.skiffs.contains_key(&SkiffKind::Standalone), |card| {
                card.child(self.action("skiffs.new", true, true, cx, |this, window, cx| {
                    this.open_skiff(SkiffKind::Standalone, window, cx);
                }))
            })
            .children(self.skiffs.iter().map(|(&kind, skiff)| {
                crate::chartroom::list_row(&self.look)
                    .child(div().flex_1().child(self.action(kind.title(), true, false, cx, move |this, window, cx| {
                        this.go(Route::Skiff(kind), window, cx);
                    })))
                    .child(words::get(if skiff.ended { "skiffs.ended" } else { "skiffs.open" }))
            }))
    }

    pub(super) fn skiff(&self, kind: SkiffKind, cx: &mut Context<Self>) -> Div {
        let Some(skiff) = self.skiffs.get(&kind) else { return self.skiffs(cx) };
        let linked = kind == SkiffKind::CheckInvestigation;
        let finding = if linked { "skiffs.finding" } else { "skiffs.fixture_reply" };
        let voyage = self.voyage.as_ref().filter(|_| linked);
        self.card()
            .when_some(voyage, |card, voyage| card.child(voyage.request.clone())
                .child(words::get("skiffs.check_question"))
                .child(div().flex().gap(self.look.length("item-gap"))
                    .child(self.action("pull_requests.open", true, false, cx, |this, window, cx| this.go(Route::PullRequest, window, cx)))
                    .child(self.action("artifacts.open_log", true, false, cx, |this, window, cx| this.go(Route::CheckLog, window, cx)))))
            .children(skiff.requests.iter().map(|request| crate::chartroom::list_row(&self.look)
                .child(div().flex().flex_col().child(request.clone()).child(words::get(finding)))))
            .when_some(voyage, |card, voyage| card
                .when(voyage.skiff_shared, |card| card.child(words::get("skiffs.shared")))
                .when(!skiff.requests.is_empty() && !skiff.ended && !voyage.skiff_shared, |card| {
                    card.child(self.action("skiffs.share", true, false, cx, |this, _, cx| {
                        if let Some(voyage) = &mut this.voyage {
                            voyage.skiff_shared = true;
                            cx.notify();
                        }
                    }))
                }))
            .when(skiff.ended, |card| card.child(words::get("skiffs.ended")))
            .when(!skiff.ended, |card| card
                .child(self.search_field("skiffs.draft", "skiffs.message", &skiff.draft))
                .child(div().flex().gap(self.look.length("item-gap"))
                    .child(self.action("skiffs.send", true, true, cx, move |this, window, cx| {
                        let skiff = this.skiffs.get_mut(&kind).expect("the open Skiff");
                        let request = skiff.draft.read(cx).value().trim().to_owned();
                        if !request.is_empty() {
                            skiff.requests.push(request);
                            skiff.draft.update(cx, |input, cx| input.set_value("", window, cx));
                            cx.notify();
                        }
                    }))
                    .child(self.action("skiffs.end", true, false, cx, move |this, _, cx| {
                        if let Some(skiff) = this.skiffs.get_mut(&kind) {
                            skiff.ended = true;
                            cx.notify();
                        }
                    }))))
    }
}
