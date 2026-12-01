//! Each kind of Job opens on its own default panes. A kind names the tabs that go first in the right column, the first in front,
//! and the tab that shows the Jobs it started. A new Job of the kind opens so; a Job that becomes the kind later gets those tabs
//! first and in front once, and one he closed stays closed. `docs/concepts/native-bridge.md`, *Job panes*.

use std::borrow::Cow;

use gpui::{App, Context, SharedString};

use super::pane_tree::{self as tree, Arrangement, Out};
use super::panes_place::pane_for;
use super::view_tabs::ViewPane;
use super::JobView;

/// The kinds of Job whose panes differ.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum JobKind {
    Ordinary,
    /// It orchestrates an open sub project.
    Orchestrator,
}

/// A kind's default.
pub(super) struct KindDefault {
    /// The tabs first in the right column's top pane, in this order, the first in front.
    pub first: &'static [&'static str],
    /// The tab that shows the Jobs it started.
    pub jobs: &'static str,
}

impl JobKind {
    /// Each kind's default. The next kind is one arm here and one in [`JobView::kind_of`].
    pub(super) fn default(self) -> KindDefault {
        match self {
            JobKind::Ordinary => KindDefault { first: &[], jobs: "children" },
            JobKind::Orchestrator => KindDefault { first: &[super::sub_project_tab::KIND], jobs: super::sub_project_tab::KIND },
        }
    }
}

/// A new Job's panes for its kind: the ordinary default with the kind's first tabs put in.
pub(super) fn default_of(kind: JobKind) -> Arrangement {
    offer_first(&tree::default_arrangement(), kind).into_owned()
}

/// The kind's first tabs go in once, first in the column's top pane, the first of them in front, and the focus stays. A tab
/// offered before gets nothing, so one he closed stays closed; one already open moves first and is marked.
pub(super) fn offer_first(was: &Arrangement, kind: JobKind) -> Out<'_> {
    let first = kind.default().first;
    let offered = |arrangement: &Arrangement, tab: &str| arrangement.offered.iter().any(|one| one == tab);
    if first.iter().all(|tab| offered(was, tab)) {
        return Cow::Borrowed(was);
    }
    let Some(pane) = pane_for(was, ViewPane::Top) else { return Cow::Borrowed(was) };
    let mut next = was.clone();
    for (at, kind) in first.iter().enumerate().filter(|(_, tab)| !offered(was, tab)) {
        if !tree::has_kind(&next, kind) {
            next = tree::add_tab(&next, &pane, kind, tree::Extras::default()).into_owned();
            let made = tree::pane_by_id(&next, &pane).and_then(|one| one.tabs.iter().rev().find(|tab| tab.kind == *kind)).map(|tab| tab.id.clone());
            if let Some(made) = made {
                next = tree::move_tab_to_pane(&next, &made, &pane, Some(at)).into_owned();
            }
        }
        next.offered.push(kind.to_string());
    }
    let front = first.first().and_then(|kind| tree::holder_of(&next, kind).and_then(|pane| pane.tabs.iter().find(|tab| tab.kind == *kind)).map(|tab| tab.id.clone()));
    if let Some(tab) = front {
        next = tree::activate(&next, &tab).into_owned();
    }
    if tree::pane_by_id(&next, &was.focus).is_some() {
        next.focus = was.focus.clone();
    }
    Cow::Owned(next)
}

impl JobView {
    /// The Job's kind, from what the Jobs list holds of it.
    pub(super) fn kind_of(&self, job: &str, cx: &App) -> JobKind {
        if self.list.read(cx).led_by(job).is_some() {
            JobKind::Orchestrator
        } else {
            JobKind::Ordinary
        }
    }

    /// The Job's kind puts its first tabs in, once. It waits for the store's answer, so a layout kept from an earlier run is not
    /// lost to it.
    pub(super) fn offer_kind_tabs(&mut self, job: &SharedString, cx: &mut Context<Self>) {
        let kind = self.kind_of(job, cx);
        let unoffered = self.arrangement_of(job).is_some_and(|arrangement| kind.default().first.iter().any(|tab| !arrangement.offered.iter().any(|one| one == tab)));
        if unoffered && self.panes_answered(job) {
            self.look_in(job, |was| offer_first(was, kind), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn front_kinds(arrangement: &Arrangement) -> Vec<String> {
        tree::panes_of(&arrangement.root).into_iter().filter_map(|pane| super::super::panes_place::front_of(pane).map(|tab| tab.kind.clone())).collect()
    }

    fn column_kinds(arrangement: &Arrangement) -> Vec<String> {
        let pane = pane_for(arrangement, ViewPane::Top).expect("the column");
        tree::pane_by_id(arrangement, &pane).map(|pane| pane.tabs.iter().map(|tab| tab.kind.clone()).collect()).unwrap_or_default()
    }

    #[test]
    fn an_ordinary_job_opens_on_the_default_and_an_orchestrator_on_sub_project_then_artifacts_and_pull_requests() {
        assert_eq!(default_of(JobKind::Ordinary), tree::default_arrangement());
        let orchestrator = default_of(JobKind::Orchestrator);
        assert_eq!(column_kinds(&orchestrator), ["sub_project", "artifacts", "pulls", "issues", "story"]);
        assert_eq!(front_kinds(&orchestrator), ["thread", "sub_project"], "Sub project in front of the column, the thread of its own pane");
        assert_eq!(orchestrator.focus, tree::default_arrangement().focus, "the keys stay on the thread");
        assert!(matches!(offer_first(&orchestrator, JobKind::Orchestrator), Cow::Borrowed(_)), "a new orchestrator is not offered it again");
    }

    #[test]
    fn a_job_that_becomes_an_orchestrator_gets_sub_project_in_front_once_and_closed_it_stays_closed() {
        let was = tree::default_arrangement();
        let turned = offer_first(&was, JobKind::Orchestrator).into_owned();
        assert_eq!(turned, default_of(JobKind::Orchestrator), "the same panes a new orchestrator opens on");
        assert!(matches!(offer_first(&turned, JobKind::Orchestrator), Cow::Borrowed(_)), "once");
        let tab = tree::holder_of(&turned, "sub_project").and_then(|pane| pane.tabs.first()).map(|tab| tab.id.clone()).expect("the tab");
        let closed = tree::close_tab(&turned, &tab).into_owned();
        assert!(matches!(offer_first(&closed, JobKind::Orchestrator), Cow::Borrowed(_)) && !tree::has_kind(&closed, "sub_project"), "closed, it stays closed");
        assert!(matches!(offer_first(&was, JobKind::Ordinary), Cow::Borrowed(_)), "an ordinary Job is offered nothing");
    }

    #[test]
    fn a_kept_arrangement_keeps_his_order_and_only_gains_sub_project_first() {
        // He moved Pull Requests before Artifacts; the turn puts Sub project first and leaves the rest as he had it.
        let was = tree::default_arrangement();
        let pulls = tree::holder_of(&was, "pulls").and_then(|pane| pane.tabs.iter().find(|tab| tab.kind == "pulls")).map(|tab| tab.id.clone()).expect("pulls");
        let column = pane_for(&was, ViewPane::Top).expect("the column");
        let his = tree::move_tab_to_pane(&was, &pulls, &column, Some(0)).into_owned();
        let turned = offer_first(&his, JobKind::Orchestrator).into_owned();
        assert_eq!(column_kinds(&turned), ["sub_project", "pulls", "artifacts", "issues", "story"]);
    }

    #[test]
    fn the_jobs_tab_of_an_orchestrator_is_sub_project_and_of_any_other_job_child_jobs() {
        assert_eq!(JobKind::Orchestrator.default().jobs, "sub_project");
        assert_eq!(JobKind::Ordinary.default().jobs, "children");
    }
}
