//! Sub project, a tab of an orchestrator's column, put in front once the Job is seen to orchestrate one. Its head is the goal a
//! line each and Ungroup; its body is the job map of the Job's children, the card Child Jobs draws, a press on one opening it.
//! `docs/concepts/feature-catalog.md`, *Sub projects*.

use std::borrow::Cow;

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString, Window};

use super::pane_tree::{self as tree, Arrangement, Out};
use super::panes_place::pane_for;
use super::view_tabs::ViewPane;
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::parts::button::{button, Kind};

/// The tab's kind in a Job's panes.
pub(super) const KIND: &str = "sub_project";
/// What the tab reads.
pub(super) const WORD: &str = "Sub project";
/// Its glyph: the sub project's own.
pub(super) const GLYPH: &str = "boxes";

/// Sub project goes in once, first in the column's top pane and in front of it, and the focus stays. A Job it was offered to
/// before gets nothing, so one he closed stays closed; one already open comes to the front and is marked.
pub(super) fn offer_sub_project(was: &Arrangement) -> Out<'_> {
    if was.offered.iter().any(|one| one == KIND) {
        return Cow::Borrowed(was);
    }
    let mut next = was.clone();
    if !tree::has_kind(&next, KIND) {
        let Some(pane) = pane_for(&next, ViewPane::Top) else { return Cow::Borrowed(was) };
        next = tree::add_tab(&next, &pane, KIND, tree::Extras::default()).into_owned();
        let made = tree::pane_by_id(&next, &pane).and_then(|one| one.tabs.iter().rev().find(|tab| tab.kind == KIND)).map(|tab| tab.id.clone());
        if let Some(made) = made {
            next = tree::move_tab_to_pane(&next, &made, &pane, Some(0)).into_owned();
        }
    }
    if let Some(tab) = tree::holder_of(&next, KIND).and_then(|pane| pane.tabs.iter().find(|tab| tab.kind == KIND)).map(|tab| tab.id.clone()) {
        next = tree::activate(&next, &tab).into_owned();
    }
    if tree::pane_by_id(&next, &was.focus).is_some() {
        next.focus = was.focus.clone();
    }
    next.offered.push(KIND.to_string());
    Cow::Owned(next)
}

impl JobView {
    /// The Job orchestrates an open sub project and has had no Sub project tab: it opens in front, once. It waits for the
    /// store's answer, so a layout kept from an earlier run is not lost to it.
    pub(super) fn offer_sub_project_tab(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let unoffered = self.arrangement_of(job).is_some_and(|arrangement| !arrangement.offered.iter().any(|one| one == KIND));
        if unoffered && self.panes_answered(job) && self.list.read(cx).led_by(job).is_some() {
            self.look_in(job, offer_sub_project, cx);
        }
    }

    pub(super) fn pane_sub_project(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let list = self.list.read(cx);
        let Some(led) = list.led_by(id) else {
            return Some(labelled(div().id("sub-project-none").text_size(look.length(token::TEXT_SM)).text_color(look.color(token::FG_MUTED)).child("No open sub project"), Role::Label, "No open sub project").into_any_element());
        };
        let heading = |word: &'static str| {
            div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_MUTED)).child(word)
        };
        let lines = led.goal.lines().map(str::trim).filter(|line| !line.is_empty()).enumerate().map(|(at, line)| {
            let line = SharedString::from(line.to_string());
            labelled(div().id(("sub-goal-line", at)).text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(line.clone()), Role::ListItem, line)
        });
        let goal = div().flex().flex_col().gap(look.length(token::SPACE_1)).child(heading("Goal")).child(labelled(div().id("sub-goal").flex().flex_col().children(lines), Role::List, "Goal"));
        let jobs = self.pane_children(id, look, cx).map(|body| div().flex().flex_col().gap(look.length(token::SPACE_1)).child(heading("Jobs")).child(body));
        let side = self.pages.get(id).map(|page| &page.side);
        let sending = side.is_some_and(|side| side.ungrouping);
        let (job, sub) = (id.clone(), led.id.clone());
        let ungroup = crate::operator::view::pressed(button(look, "sub-ungroup", Kind::Secondary, None, "Ungroup", sending), cx, move |this, window, cx| this.ungroup(&job, &sub, window, cx));
        let refused = side.and_then(|side| side.ungroup_refused.clone()).map(|why| super::acts::refusal(look, "sub-ungroup", why));
        let head = div().flex().flex_col().gap(look.length(token::SPACE_2)).child(goal).child(div().flex().child(labelled(ungroup, Role::Button, "Ungroup"))).children(refused);
        Some(div().flex().flex_col().gap(look.length(token::SPACE_4)).child(head).children(jobs).into_any_element())
    }

    /// Ungroup: Fleet drops the sub project and its head leaves the Jobs list; its Jobs, this one among them, are untouched. A
    /// refusal is said under the button.
    fn ungroup(&mut self, job: &SharedString, sub: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self.pages.get_mut(job) else { return };
        if page.side.ungrouping {
            return;
        }
        page.side.ungrouping = true;
        page.side.ungroup_refused = None;
        let sent = self.list.update(cx, |list, cx| list.ungroup_sub_project(sub, cx));
        let job = job.clone();
        cx.spawn_in(window, async move |this, cx| {
            let answer = sent.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(page) = this.pages.get_mut(&job) {
                    page.side.ungrouping = false;
                    page.side.ungroup_refused = answer.err().map(SharedString::from);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front_kinds(arrangement: &Arrangement) -> Vec<String> {
        tree::panes_of(&arrangement.root).into_iter().filter_map(|pane| super::super::panes_place::front_of(pane).map(|tab| tab.kind.clone())).collect()
    }

    #[test]
    fn sub_project_goes_first_in_the_column_and_in_front_once_with_the_thread_left_in_front_of_its_pane() {
        let was = tree::default_arrangement();
        let opened = offer_sub_project(&was).into_owned();
        let column = tree::holder_of(&opened, KIND).expect("the column holds it");
        assert_eq!(column.tabs.first().map(|tab| tab.kind.as_str()), Some(KIND), "first in its pane");
        assert_eq!(front_kinds(&opened), ["thread", KIND], "in front of the column, and the thread of its own pane");
        assert_eq!(opened.focus, was.focus, "the keys stay where they were");
        assert!(matches!(offer_sub_project(&opened), Cow::Borrowed(_)), "once");
        let tab = column.tabs[0].id.clone();
        let closed = tree::close_tab(&opened, &tab).into_owned();
        assert!(matches!(offer_sub_project(&closed), Cow::Borrowed(_)) && !tree::has_kind(&closed, KIND), "closed, it stays closed");
    }

    /// The Job that started a child, orchestrating a sub project of two lines: its tab draws the goal a line each, the Jobs as
    /// the job map and Ungroup, and Ungroup drops the sub project.
    #[gpui::test]
    fn the_tab_draws_the_goal_the_jobs_and_ungroup_and_ungroup_drops_the_sub_project(cx: &mut gpui::TestAppContext) {
        use super::super::column_strip::tests::drawn::{fresh, opened};
        use super::super::parts_fold::drawn;
        let (view, cx) = opened(cx, "mock-19");
        let list = view.read_with(cx, |view, _| view.list.clone());
        let sub = ipc::SubProject {
            id: "s1".into(),
            project: String::new(),
            name: "Rows from Fleet".into(),
            goal: "Rows from Fleet\n\nThe phone reads them".into(),
            jobs: Vec::new(),
            features: Vec::new(),
            orchestrator: Some(ipc::SessionId::carried("mock-19")),
            started_at: ipc::Instant::carried("2026-11-27T09:12:00.000Z"),
            ended_at: None,
        };
        list.update(cx, |list, cx| list.hold_subs(vec![sub], cx));
        view.update_in(cx, |view, _, cx| view.open_kind(KIND, cx));
        fresh(cx);
        assert!(drawn(cx, Role::ListItem, "Rows from Fleet") && drawn(cx, Role::ListItem, "The phone reads them"), "a line each, the empty one left out");
        assert!(drawn(cx, Role::Group, "Child Jobs") && drawn(cx, Role::Button, "Deliver the child tab, working"), "the Jobs are the map Child Jobs draws");
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, "Ungroup").map(|one| one.bounds.center()))
            .expect("Ungroup is drawn");
        cx.simulate_click(at, gpui::Modifiers::none());
        fresh(cx);
        assert!(list.read_with(cx, |list, _| list.led_by("mock-19").is_none()), "the sub project is dropped");
        assert!(drawn(cx, Role::Label, "No open sub project"));
    }
}
