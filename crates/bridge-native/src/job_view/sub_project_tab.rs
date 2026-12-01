//! Sub project, an orchestrator's one tab of the Jobs it started, in front of its column by its kind's default (`job_kind.rs`).
//! Its head is the goal a line each and Ungroup; under it is the job map of the Job's children, the map Child Jobs draws for any
//! other Job, a press on one opening it. `docs/concepts/feature-catalog.md`, *Sub projects*.

use gpui::{div, prelude::*, AnyElement, Context, FontWeight, Role, SharedString, Window};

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

impl JobView {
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
        let jobs = self.pane_children(id, look, cx);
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
    use super::super::column_strip::tests::drawn::fresh;
    use super::super::parts_fold::drawn;
    use super::*;

    /// A sub project of two lines that mock-19, which started a child, orchestrates.
    fn led() -> ipc::SubProject {
        ipc::SubProject {
            id: "s1".into(),
            project: String::new(),
            name: "Rows from Fleet".into(),
            goal: "Rows from Fleet\n\nThe phone reads them".into(),
            jobs: Vec::new(),
            features: Vec::new(),
            orchestrator: Some(ipc::SessionId::carried("mock-19")),
            started_at: ipc::Instant::carried("2026-11-27T09:12:00.000Z"),
            ended_at: None,
        }
    }

    fn press(cx: &mut gpui::VisualTestContext, role: Role, name: &str) {
        let at = cx
            .update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|one| one.bounds.center()))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at, gpui::Modifiers::none());
        fresh(cx);
    }

    /// An orchestrator first shown: it opens on Sub project in front, with the goal, Ungroup and the map, and has no Child Jobs
    /// tab. Its pinned Jobs it started line opens Sub project and stays folded.
    #[gpui::test]
    fn an_orchestrator_opens_on_sub_project_with_no_child_jobs_tab_and_its_pinned_line_opens_sub_project(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let jobs = crate::mock::jobs("job-workflow").expect("the fixture decodes");
        let threads = crate::mock::threads("job-workflow").expect("the threads decode");
        let list = cx.new(|cx| crate::jobs::JobsList::mock(&jobs, cx));
        list.update(cx, |list, cx| list.hold_subs(vec![led()], cx));
        let (view, cx) = cx.add_window_view({
            let list = list.clone();
            move |window, cx| JobView::new(list, Some(threads), window, cx)
        });
        cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(1200.)));
        list.update(cx, |list, cx| list.open("mock-19".into(), cx));
        fresh(cx);
        fresh(cx);
        assert!(drawn(cx, Role::Tab, "Job column: Sub project"), "Sub project is in the column");
        assert!(!drawn(cx, Role::Tab, "Job column: Child Jobs"), "and Child Jobs is not offered");
        assert!(drawn(cx, Role::ListItem, "Rows from Fleet") && drawn(cx, Role::Button, "Ungroup"), "Sub project is in front");
        assert!(drawn(cx, Role::Button, "Deliver the child tab, working"), "with the map of its Jobs");
        view.update_in(cx, |view, _, cx| view.open_kind("artifacts", cx));
        fresh(cx);
        assert!(!drawn(cx, Role::Button, "Ungroup"), "Artifacts is in front");
        press(cx, Role::Button, "Jobs it started, folded");
        assert!(drawn(cx, Role::Button, "Ungroup"), "the pinned line brings Sub project to the front");
        assert!(drawn(cx, Role::Button, "Jobs it started, folded"), "and the line stays folded");
    }

    /// The Job that started a child, orchestrating a sub project of two lines: its tab draws the goal a line each, the Jobs as
    /// the job map and Ungroup, and Ungroup drops the sub project.
    #[gpui::test]
    fn the_tab_draws_the_goal_the_jobs_and_ungroup_and_ungroup_drops_the_sub_project(cx: &mut gpui::TestAppContext) {
        use super::super::column_strip::tests::drawn::opened;
        let (view, cx) = opened(cx, "mock-19");
        let list = view.read_with(cx, |view, _| view.list.clone());
        list.update(cx, |list, cx| list.hold_subs(vec![led()], cx));
        view.update_in(cx, |view, _, cx| view.open_kind(KIND, cx));
        fresh(cx);
        assert!(drawn(cx, Role::ListItem, "Rows from Fleet") && drawn(cx, Role::ListItem, "The phone reads them"), "a line each, the empty one left out");
        assert!(drawn(cx, Role::Group, "Child Jobs") && drawn(cx, Role::Button, "Deliver the child tab, working"), "the Jobs are the map Child Jobs draws");
        press(cx, Role::Button, "Ungroup");
        assert!(list.read_with(cx, |list, _| list.led_by("mock-19").is_none()), "the sub project is dropped");
        assert!(drawn(cx, Role::Label, "No open sub project"));
    }
}
