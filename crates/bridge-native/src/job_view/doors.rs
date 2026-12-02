//! The Job view's doors (`crate::screens`), handed in as it binds: what the screens below it open, drive and hold of it.

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;

use gpui::{prelude::*, AnyView, App, Entity, Focusable, KeyDownEvent, Window};

use super::mod_panel::{ModPanel, ModPanelAsked};
use super::story::{StoryEvent, StoryTab};
use super::JobView;
use crate::fleet::FleetConnection;
use crate::jobs::JobsList;
use crate::keymap::Act;
use crate::screens::{Doors, Heard, Hosted, JobArea};

pub(crate) fn hand_in(cx: &mut App) {
    let doors = cx.default_global::<Doors>();
    doors.job_area = Some(job_area);
    doors.open_over = Some(super::open_over);
    doors.choose_to_judge = Some(super::choose_to_judge);
    doors.ask_judge_tab = Some(super::ask_judge_tab);
    doors.ask_judge_choice = Some(super::ask_judge_choice);
    doors.redraw_job_view = Some(redraw);
    doors.hand_over_place = Some(super::hand_over_place);
    doors.listen_scene = Some(super::listen_scene);
    doors.walk_scene = Some(super::walk_scene);
    doors.try_scene = Some(super::ready_card::try_scene);
    doors.aim_page = Some(aim_page);
    doors.select_page = Some(select_page);
    doors.mod_panel = Some(mod_panel);
    doors.story = Some(story);
}

/// The open Job's view as the Jobs screen holds it.
struct Area(Entity<JobView>);

impl JobArea for Area {
    fn view(&self) -> AnyView {
        self.0.clone().into()
    }

    fn drawn(&self, cx: &App) -> Rc<Cell<u64>> {
        self.0.read(cx).drawn()
    }

    fn redraw(&self, cx: &mut App) {
        self.0.update(cx, |_, cx| cx.notify());
    }

    fn review_up(&self, cx: &App) -> bool {
        self.0.read(cx).review_up()
    }

    fn voice(&self, cx: &App) -> crate::voice::Engine {
        self.0.read(cx).voice()
    }

    fn teach_row(&self, text: String, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |view, cx| view.teach_row(text, window, cx));
    }

    fn close_review(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |view, cx| view.close_review(window, cx));
    }

    fn to_composer(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |view, cx| view.to_composer(window, cx));
    }

    fn side_chat_act(&self, act: &Act, window: &mut Window, cx: &mut App) -> bool {
        self.0.update(cx, |view, cx| view.side_chat_act(act, window, cx))
    }

    fn pane_act(&self, act: &Act, window: &mut Window, cx: &mut App) -> bool {
        self.0.update(cx, |view, cx| view.pane_act(act, window, cx))
    }

    fn tile_key(&self, event: &KeyDownEvent, window: &mut Window, cx: &mut App) -> bool {
        self.0.update(cx, |view, cx| view.tile_key(event, window, cx))
    }
}

fn job_area(list: Entity<JobsList>, threads: Option<HashMap<String, ipc::JobThread>>, window: &mut Window, cx: &mut App) -> Rc<dyn JobArea> {
    Rc::new(Area(cx.new(|cx| JobView::new(list, threads, window, cx))))
}

fn redraw(cx: &mut App) {
    if let Some(view) = JobView::live(cx) {
        view.update(cx, |_, cx| cx.notify());
    }
}

fn aim_page(target: ipc::WalkTarget, press: bool, cx: &mut App) -> Option<async_channel::Receiver<bool>> {
    super::page_tab::page_in_front(cx).map(|page| page.update(cx, |page, cx| page.aim(target, press, cx)))
}

fn select_page(cx: &mut App) -> Option<async_channel::Receiver<bool>> {
    super::page_tab::page_in_front(cx).map(|page| page.update(cx, |page, cx| page.select(cx)))
}

fn mod_panel(name: String, fleet: Option<Entity<FleetConnection>>, asked: Heard<ModPanelAsked>, window: &mut Window, cx: &mut App) -> Hosted {
    let panel = cx.new(|cx| ModPanel::new(name, fleet, cx));
    let heard = window.subscribe(&panel, cx, move |_, said: &ModPanelAsked, window, cx| asked(said, window, cx));
    let focus = panel.focus_handle(cx);
    Hosted { view: panel.into(), focus, heard }
}

/// A Story nested in a host, as the feature overlay holds one, opened at the ask `ask`.
fn story(fleet: Option<Entity<FleetConnection>>, job: String, ask: String, told: Heard<StoryEvent>, window: &mut Window, cx: &mut App) -> Hosted {
    let story = cx.new(|cx| match &fleet {
        Some(fleet) => StoryTab::live(fleet, job, true, window, cx),
        None => StoryTab::mock(job, true, window, cx),
    });
    story.update(cx, |story, cx| story.put_ask(ask, cx));
    let heard = window.subscribe(&story, cx, move |_, said: &StoryEvent, window, cx| told(said, window, cx));
    let focus = story.focus_handle(cx);
    Hosted { view: story.into(), focus, heard }
}
