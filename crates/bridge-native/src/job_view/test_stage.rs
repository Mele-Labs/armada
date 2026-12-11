//! A Job view showing a live Job over a stand-in Fleet, with a slot over it for the bar a test draws, for the tests of what a
//! Job's thread offers.

use std::rc::Rc;

use gpui::{div, prelude::*, AnyElement, Context, Entity, Render, TestAppContext, VisualTestContext, Window};

use super::parts_fold::redraw;
use super::JobView;
use crate::fleet::FleetConnection;

/// The Job the view shows, whose record is a live one.
pub(super) const JOB: &str = "mock-01";

/// The window's root: the Job view, and over it the bar a test asks the view to draw.
pub(super) struct Stage {
    job: Entity<JobView>,
    pub bar: Option<Rc<dyn Fn(&mut JobView, &mut Context<JobView>) -> Option<AnyElement>>>,
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar: Option<AnyElement> = self.bar.clone().and_then(|draw| self.job.update(cx, |job, cx| draw(job, cx)));
        div().size_full().child(self.job.clone()).children(bar)
    }
}

/// The Job view with `JOB` open.
pub(super) fn staged(cx: &mut TestAppContext) -> (Entity<JobView>, Entity<Stage>, &mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
        crate::features::chosen::forget_all(cx);
    });
    let jobs = crate::data_source::get().jobs("job-for-you").expect("the fixture decodes");
    let threads = crate::data_source::get().threads("job-for-you").expect("the threads decode");
    let fleet = cx.new(FleetConnection::idle);
    fleet.update(cx, |fleet, _| fleet.hold_threads(threads.into_values()));
    let list = cx.new(|cx| crate::jobs::JobsList::mock_over(&jobs, fleet, cx));
    let (stage, cx) = cx.add_window_view({
        let list = list.clone();
        move |window, cx| Stage { job: cx.new(|cx| JobView::new(list, None, window, cx)), bar: None }
    });
    let view = stage.read_with(cx, |stage, _| stage.job.clone());
    cx.simulate_resize(gpui::size(gpui::px(1400.), gpui::px(900.)));
    list.update(cx, |list, cx| list.open(JOB.to_string().into(), cx));
    redraw(cx);
    (view, stage, cx)
}
