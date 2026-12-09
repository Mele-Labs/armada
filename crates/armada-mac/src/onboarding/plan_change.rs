//! A connected fixture for changing the UAT step without interrupting implementation.

use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum State {
    Ready,
    Returned,
    Approved,
}

pub(super) struct Change {
    pub(super) state: State,
    previous: kickoff::Plan,
    proposed: kickoff::Plan,
    resubmitted: bool,
}

impl Change {
    pub(super) fn previous_id(&self) -> String {
        self.previous.short_id()
    }

    pub(super) fn holds_uat(&self) -> bool {
        self.state != State::Approved
    }
}

impl Onboarding {
    pub(super) fn propose_plan_change(&mut self, cx: &mut Context<Self>) {
        let Some(voyage) = self.voyage.as_mut().filter(|voyage| voyage.can_propose_change()) else { return };
        let Some(plan) = &voyage.approved_plan else { return };
        let mut proposed = plan.clone();
        proposed.revision += 1;
        proposed.environment = kickoff::Environment::Configure;
        proposed.revision_note = Some(words::get("plan_change.diff").to_owned());
        voyage.change = Some(Change {
            state: State::Ready, previous: plan.clone(), proposed, resubmitted: false,
        });
        // If the first UAT attempt already finished, the changed scenario needs a new one.
        voyage.completed_steps = voyage.completed_steps.min(Post::Surveyor.index());
        self.fixture_check = None;
        cx.notify();
    }

    pub(super) fn approve_plan_change(&mut self, cx: &mut Context<Self>) {
        let Some(voyage) = self.voyage.as_mut().filter(|voyage| !voyage.stopped) else { return };
        let Some(change) = voyage.change.as_mut().filter(|change| change.state == State::Ready) else { return };
        voyage.approved_plan = Some(change.proposed.clone());
        change.state = State::Approved;
        if voyage.completed_steps == Post::Surveyor.index() && self.kickoff_transition.is_none() {
            self.run_crew(cx);
        }
        cx.notify();
    }

    pub(super) fn change_alert(&self, cx: &mut Context<Self>) -> Div {
        crate::chartroom::list_row(&self.look)
            .child(div().flex_1().flex().flex_col()
                .child(words::get("plan_change.title"))
                .children(self.voyage.as_ref().map(|voyage| voyage.title.clone())))
            .child(self.action("plan_change.open", true, true, cx, |this, window, cx| {
                this.go(Route::PlanChange, window, cx);
            }))
    }

    pub(super) fn plan_change(&self, cx: &mut Context<Self>) -> Div {
        let Some(voyage) = &self.voyage else { return div() };
        let Some(change) = &voyage.change else { return div() };
        let (work, tone) = self.crew_state(Post::Carpenter);
        let state = match change.state {
            State::Ready => "plan_change.ready",
            State::Returned => "plan_change.returned",
            State::Approved => "plan_change.approved",
        };
        self.card().border_color(self.look.color("sitting-border"))
            .child(div().font_weight(self.look.weight("title-weight")).child(voyage.title.clone()))
            .child(div().font_family("Fragment Mono").text_color(self.look.color("secondary"))
                .child(format!("{} {} · {} {}", words::get("plan_change.from"), change.previous_id(),
                    words::get(if change.state == State::Approved { "kickoff.revision_id" } else { "plan_change.revision" }), change.proposed.short_id())))
            .child(div().child(words::get(state)))
            .when(change.resubmitted, |card| {
                card.child(words::get("plan_change.revised_detail"))
            })
            .child(crate::chartroom::list_row(&self.look)
                .child(div().flex_1().child(words::get("plan_change.independent")))
                .child(div().text_color(self.look.color(tone)).child(words::get(work))))
            .child(crate::chartroom::list_row(&self.look)
                .child(div().flex_1().child(words::get("plan_change.diff")))
                .child(div().text_color(self.look.color(if change.holds_uat() { "warning" } else { "success" }))
                    .child(words::get(if change.holds_uat() { "plan_change.held" }
                        else if voyage.crew_finished() { "plan_change.fresh_uat_passed" } else { "plan_change.fresh_uat" }))))
            .child(div().child(words::get("plan_change.evidence")))
            .child(div().flex().flex_wrap().gap(self.look.length("item-gap"))
                .child(self.action("plan_change.baseline", true, false, cx, |this, window, cx| this.go(Route::PlanBaseline, window, cx)))
                .child(self.action("plan_change.open_evidence", true, false, cx, |this, window, cx| this.go(Route::PlanEvidence, window, cx)))
                .when(voyage.crew_finished(), |row| row.child(self.action("artifacts.open_log", true, false, cx,
                    |this, window, cx| this.go(Route::CheckLog, window, cx)))))
            .child(self.source_link("plan_change.source", voyage.title.clone(), cx, |this, window, cx| this.go(Route::Voyage, window, cx)))
            .when(change.state == State::Ready && !voyage.stopped, |card| card.child(div().flex().gap(self.look.length("item-gap"))
                .child(self.action("plan_change.send_back", true, false, cx, |this, _, cx| {
                    if let Some(change) = this.voyage.as_mut().and_then(|voyage| voyage.change.as_mut()) {
                        change.state = State::Returned;
                        cx.notify();
                    }
                }))
                .child(self.action("plan_change.approve", true, true, cx, |this, _, cx| this.approve_plan_change(cx)))))
            .when(change.state == State::Returned && !voyage.stopped, |card| card.child(
                self.action("plan_change.revise", true, true, cx, |this, _, cx| {
                    if let Some(change) = this.voyage.as_mut().and_then(|voyage| voyage.change.as_mut()) {
                        change.proposed.revision += 1;
                        change.proposed.revision_note = Some(format!("{} {}", words::get("plan_change.diff"), words::get("plan_change.revised_detail")));
                        change.resubmitted = true;
                        change.state = State::Ready;
                        cx.notify();
                    }
                })))
    }

    pub(super) fn plan_baseline(&self, cx: &mut Context<Self>) -> Div {
        let Some(change) = self.voyage.as_ref().and_then(|voyage| voyage.change.as_ref()) else { return div() };
        let plan = &change.previous;
        self.card()
            .child(format!("{} {}", words::get("kickoff.revision_id"), plan.short_id()))
            .child(plan.brief.clone())
            .child(plan.repositories.join(", "))
            .child(words::get(match plan.environment {
                kickoff::Environment::Hold => "kickoff.hold",
                kickoff::Environment::Skip => "kickoff.skip",
                kickoff::Environment::Configure => "kickoff.set_host",
            }))
            .child(self.kickoff_steps(plan, None))
            .child(crate::chartroom::list_row(&self.look).child(words::get("plan_change.evidence")))
            .child(self.action("plan_change.open", true, false, cx, |this, window, cx| this.go(Route::PlanChange, window, cx)))
    }

    pub(super) fn plan_evidence(&self, cx: &mut Context<Self>) -> Div {
        let Some(voyage) = &self.voyage else { return div() };
        let Some(change) = &voyage.change else { return div() };
        let (state, tone) = self.crew_state(Post::Carpenter);
        self.card()
            .child(format!("{} {}", words::get("plan_change.from"), change.previous_id()))
            .child(crate::chartroom::list_row(&self.look).flex_col().items_start()
                .child(words::get("plan_change.independent"))
                .child(words::get("kickoff.recovery_evidence"))
                .child(div().text_color(self.look.color(tone)).child(words::get(state))))
            .child(words::get("plan_change.evidence"))
            .child(crate::chartroom::list_row(&self.look)
                .child(div().flex_1().child(words::get("plan_change.diff")))
                .child(words::get(if change.holds_uat() { "plan_change.held" }
                    else if voyage.crew_finished() { "plan_change.fresh_uat_passed" }
                    else { "plan_change.fresh_uat" })))
            .child(self.action("plan_change.open", true, false, cx, |this, window, cx| this.go(Route::PlanChange, window, cx)))
    }

    pub(super) fn change_on_voyage(&self, voyage: &Voyage, cx: &mut Context<Self>) -> Option<AnyElement> {
        if voyage.change.is_some() {
            Some(self.change_alert(cx).into_any_element())
        } else if voyage.can_propose_change() {
            Some(self.action("plan_change.propose", true, false, cx, |this, window, cx| {
                this.propose_plan_change(cx);
                this.go(Route::PlanChange, window, cx);
            }))
        } else {
            None
        }
    }
}
