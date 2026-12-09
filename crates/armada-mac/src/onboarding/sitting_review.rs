//! Final Sitting for the connected Voyage fixture.

use super::*;

impl Onboarding {
    pub(super) fn sitting_name(voyage: &Voyage) -> String {
        words::get("sitting_review.named").replace("{voyage}", &voyage.title)
    }

    fn sitting_is_wide(&self, window: &Window, cx: &App) -> bool {
        let rail = self.home.as_ref().map_or(self.look.length("rail-width"), |home| home.read(cx).rail_width());
        window.viewport_size().width - rail >= self.look.length("sitting-review-wide")
    }

    pub(super) fn review(&self, window: &Window, cx: &mut Context<Self>) -> Div {
        let Some(voyage) = self.voyage.as_ref().filter(|voyage| voyage.sitting_ready()) else {
            return self.card().child(words::get("onboarding.no_sitting"));
        };
        let look = &self.look;
        let recorded = voyage.decision.is_some();
        let wide = self.sitting_is_wide(window, cx);
        let decision_visible = wide || !self.sitting_discussion_visible;
        let mono = || div().font_family("Fragment Mono").text_size(look.length("label-text"));
        let marker = |tone| div().size(look.length("sitting-status-dot")).rounded(look.length("pill-radius")).bg(look.color(tone));
        let status = voyage.decision.unwrap_or("sitting_review.waiting");
        let title = |key| div().font_weight(look.weight("title-weight")).child(words::get(key));
        let quiet = |key| div().text_color(look.color("on-surface-variant")).child(words::get(key));

        let selected_action = if voyage.hold_selected { "sitting_review.record_hold" } else { "onboarding.approve" };
        let header = div().flex().flex_col().gap(look.length("sitting-section-space"))
            .child(div().flex().items_center().justify_between()
                .child(self.workspace_breadcrumb("onboarding.sittings", Route::Sittings, cx))
                .when(decision_visible && wide, |bar| bar.child(mono().text_color(look.color("on-surface-variant"))
                    .child(words::get("sitting_review.shortcuts")))))
            .child(div().flex().items_end().justify_between().gap(look.length("panel-gap"))
                .when(!wide, |bar| bar.flex_col().items_start())
                .child(div().flex().min_w_0().w_full().flex_col().gap(look.length("caption-gap"))
                    .child(div().flex().flex_wrap().items_center().gap(look.length("item-gap"))
                        .child(div().min_w_0().max_w_full().font_weight(look.weight("title-weight")).font_family("Voyage Label")
                            .text_size(look.length(if wide { "display-text" } else { "title-text" }))
                            .line_height(look.length(if wide { "display-line" } else { "title-line" }))
                            .whitespace_normal().child(Self::sitting_name(voyage)))
                        .child(div().rounded(look.length("pill-radius")).px(look.length("item-gap")).bg(look.color("warning-container"))
                            .text_color(look.color("on-warning-container")).child(words::get(status))))
                    .child(quiet("sitting_review.prepared")))
                .child(div().flex().flex_wrap().flex_shrink_0().gap(look.length("item-gap"))
                    .child(self.action("sitting_review.skip", true, false, cx, |this, window, cx| {
                        this.go(Route::Sittings, window, cx);
                    }))
                    .when(!recorded && decision_visible, |actions| actions.child(self.action(selected_action, true, true, cx, |this, _, cx| this.record_sitting_decision(cx))))));
        let agenda = div().min_w_0().flex().flex_col().gap(look.length("item-gap"))
                    .child(div().flex().justify_between()
                        .child(quiet("sitting_review.agenda"))
                        .child(mono().child(words::get("sitting_review.one_item"))))
                    .child(self.card().flex_row().items_start().border_color(look.color("primary").opacity(0.5))
                        .child(img(self.crew[0].clone()).size(look.length("sitting-agenda-avatar")).rounded(look.length("pill-radius")))
                        .child(div().min_w_0().flex_1().child(voyage.title.clone()).child(quiet("sitting_review.question")))
                        .child(marker(if recorded { "success" } else { "warning" })));
        let detail = div().min_w_0().flex().flex_col().gap(look.length("sitting-section-space"))
                    .child(self.card().p(look.length("sitting-section-space"))
                        .child(div().flex().flex_wrap().items_start().justify_between().gap(look.length("panel-gap"))
                            .child(div().min_w_0().flex_1().flex().flex_col().gap(look.length("caption-gap"))
                                .child(mono().text_color(look.color("primary")).child(voyage.repo.clone()))
                                .child(title("sitting_review.question").text_size(look.length("title-text")))
                                .child(quiet("sitting_review.context"))
                                .children(voyage.approved_plan.as_ref().map(|plan| mono()
                                    .child(format!("{} {}", words::get("kickoff.revision_id"), plan.short_id())))))
                            .child(self.source_link("plan_change.source", voyage.title.clone(), cx, |this, window, cx| this.go(Route::Voyage, window, cx))))
                        .when(recorded, |card| card.child(quiet(status)))
                        .when(!recorded, |card| card.children([
                            (false, "sitting_review.release", "sitting_review.release_detail"),
                            (true, "sitting_review.defer", "sitting_review.defer_detail"),
                        ].into_iter().map(|(hold, label, description)| {
                            let selected = hold == voyage.hold_selected;
                            let change = cx.listener(move |this, _: &bool, _, cx| {
                                if let Some(voyage) = this.voyage.as_mut() {
                                    voyage.hold_selected = hold;
                                    cx.notify();
                                }
                            });
                            let option = gpui_base::Radio::new(label).checked(selected).w_full()
                                .p(look.length("panel-gap")).rounded(look.length("item-radius"))
                                .border(look.length("hairline")).border_color(look.color(if selected { "primary" } else { "outline-variant" }).opacity(0.5))
                                .bg(if selected { look.color("primary-container").opacity(0.25) } else { look.color("surface-container-low") })
                                .cursor_pointer().accessibility_label(words::get(label))
                                .child(div().flex().w_full().items_start().gap(look.length("sitting-option-gap"))
                                    .child(div().mt(look.length("sitting-radio-offset")).size(look.length("sitting-radio-size")).flex_shrink_0().rounded(look.length("pill-radius"))
                                        .border(look.length("hairline")).border_color(look.color(if selected { "primary" } else { "outline-variant" }))
                                        .flex().items_center().justify_center()
                                        .when(selected, |mark| mark.child(div().size(look.length("sitting-status-dot")).rounded(look.length("pill-radius")).bg(look.color("primary")))))
                                    .child(div().min_w_0().flex().flex_col().items_start()
                                        .child(div().flex().items_center().gap(look.length("item-gap")).child(title(label))
                                            .when(!hold, |row| row.child(div().rounded(look.length("pill-radius")).px(look.length("item-gap"))
                                                .bg(look.color("primary-container")).text_color(look.color("on-primary-container"))
                                                .text_size(look.length("label-text")).child(words::get("sitting_review.first_mate_pick")))))
                                        .child(quiet(description))))
                                .on_change(move |checked, _, window, cx| change(&checked, window, cx));
                            labelled(div().id(label).child(option), Role::RadioButton, words::get(label))
                        }))))
                    .child(div().flex().flex_col().gap(look.length("sitting-option-gap"))
                        .child(quiet("sitting_review.evidence"))
                        .child(div().pl(look.length("sitting-evidence-inset")).py(look.length("sitting-evidence-padding")).border_l(look.length("sitting-evidence-rule"))
                            .border_color(look.color("secondary").opacity(0.5))
                            .child(div().flex().items_center().gap(look.length("item-gap"))
                                .child(img(self.crew[Post::Surveyor.index()].clone()).size(look.length("sitting-evidence-avatar")).rounded(look.length("pill-radius")))
                                .child(mono().text_color(look.color("secondary")).child(words::get("sitting_review.staging"))))
                            .child(quiet(if voyage.uat_skipped() { "sitting_review.uat_skipped" } else if voyage.change.is_some() { "plan_change.fresh_uat_passed" } else { "sitting_review.uat_passed" })))
                        .child(div().pl(look.length("sitting-evidence-inset")).py(look.length("sitting-evidence-padding")).border_l(look.length("sitting-evidence-rule"))
                            .border_color(look.color("primary").opacity(0.6))
                            .child(mono().text_color(look.color("primary")).child(words::get("sitting_review.checks")))
                            .child(div().flex().items_center().justify_between().gap(look.length("item-gap"))
                                .child(quiet("sitting_review.check_passed"))
                                .child(self.action("artifacts.open_log", true, false, cx, |this, window, cx| this.go(Route::CheckLog, window, cx)))))
                        .when(voyage.change.is_some(), |evidence| evidence.child(self.change_alert(cx))));
        let discussion = self.sitting_discussion(voyage, cx);
        let workspace = div().flex().gap(look.length("panel-gap")).items_start();
        let workspace = if wide {
            workspace.child(agenda.w(look.length("sitting-agenda-width")).flex_none())
                .child(detail.flex_1())
                .child(discussion.w(look.length("sitting-thread-width")).flex_none())
        } else {
            workspace.flex_col().child(agenda.w_full())
                .child(div().flex().gap(look.length("caption-gap"))
                    .children([(false, "sitting_review.item_tab"), (true, "sitting_review.discussion_tab")]
                        .map(|(discussion, key)| {
                            let selected = self.sitting_discussion_visible == discussion;
                            labelled(div().id(format!("{key}.selection")).aria_selected(selected)
                                .child(self.action(key, true, selected, cx, move |this, _, cx| {
                                    this.sitting_discussion_visible = discussion;
                                    cx.notify();
                                })), Role::Tab, words::get(key))
                        })))
                .child(if self.sitting_discussion_visible { discussion.w_full() } else { detail.w_full() })
        };
        header.child(workspace)
    }
    pub(super) fn sitting_key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if *self.route.current() != Route::Review || self.palette.is_some() || self.report.is_some()
            || (!self.sitting_is_wide(window, cx) && self.sitting_discussion_visible)
            || self.report_menu.is_some() || self.sitting_question.read(cx).focus_handle(cx).is_focused(window)
        {
            return;
        }
        let key = &event.keystroke;
        if key.modifiers.platform && key.key == "enter" {
            self.record_sitting_decision(cx);
            cx.stop_propagation();
        } else if !key.modifiers.platform && !key.modifiers.alt && !key.modifiers.control && matches!(key.key.as_str(), "1" | "2") {
            if let Some(voyage) = self.voyage.as_mut().filter(|voyage| voyage.decision.is_none()) {
                voyage.hold_selected = key.key == "2";
                cx.notify();
            }
        }
    }

    fn record_sitting_decision(&mut self, cx: &mut Context<Self>) {
        let hold = self.voyage.as_ref().is_some_and(|voyage| voyage.hold_selected);
        self.decide(if hold { "onboarding.held" } else { "onboarding.approved" }, cx);
    }

    fn sitting_discussion(&self, voyage: &Voyage, cx: &mut Context<Self>) -> Div {
        let look = &self.look;
        self.card()
            .child(div().flex().items_center().gap(look.length("item-gap"))
                .child(img(self.crew[0].clone()).size(look.length("mark-size")).rounded(look.length("pill-radius")))
                .child(div().min_w_0().flex_1().flex().flex_col().gap(look.length("caption-gap"))
                    .child(div().font_weight(look.weight("title-weight")).child(words::get("sitting_review.thread_title")))
                    .child(div().text_size(look.length("small-text")).text_color(look.color("on-surface-variant"))
                        .child(words::get("sitting_review.scoped")))))
            .child(div().id("sitting-review-thread").flex().flex_col().gap(look.length("item-gap"))
                .max_h(look.length("sitting-thread-scroll")).overflow_y_scroll().border_l(look.length("sitting-evidence-rule")).border_color(look.color("outline-variant"))
                .pl(look.length("sitting-evidence-inset"))
                .child(words::get("sitting_review.example_question"))
                .child(words::get("sitting_review.answer"))
                .children(voyage.sitting_questions.iter().map(|question| div()
                    .child(format!("{} {question}", words::get("kickoff.you")))
                    .child(words::get("sitting_review.answer")))))
            .child(div().id("sitting-review-reply").flex().items_center().gap(look.length("item-gap"))
                .on_key_down(cx.listener(|_, event: &gpui::KeyDownEvent, _, cx| {
                    if matches!(event.keystroke.key.as_str(), "1" | "2" | "enter") {
                        cx.stop_propagation();
                    }
                }))
                .child(labelled(div().id("sitting-question").flex_1().min_w_0().child(Input::new(&self.sitting_question)),
                    Role::TextInput, words::get("sitting_review.ask_placeholder")))
                .child(self.action("sitting_review.ask", true, false, cx, |this, window, cx| {
                    let question = this.sitting_question.read(cx).value().trim().to_owned();
                    if let Some(voyage) = this.voyage.as_mut().filter(|_| !question.is_empty()) {
                        voyage.sitting_questions.push(question);
                        this.sitting_question.update(cx, |input, cx| input.set_value("", window, cx));
                        cx.notify();
                    }
                })))
    }

}
