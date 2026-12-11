//! A project's first mate: its row pinned at the top of the Jobs list, and where a Job opens, the Job view on its session.
//! `.armada/documents/first-mate-bridge.html`, approved 2 and 3 Dec 2026.
//!
//! It is laid out as a Job is, panes, strips, + and drag, with its own tabs (`pane_tree::mate_arrangement`): its thread on the
//! left, with each item it brings drawn as its card over the box (`job_view/mate_card.rs`), and on the right Record, with the
//! area chips at its head, and Does on its own, with its errands and his reminders over its Settings page. Only the first mate has
//! those two tabs. His rulings of 3 Dec 2026: a hand-built talk never showed its replies, and Talk and Record over the panes
//! read as a second strip of tabs.
//! A walk draws what the wire does not carry from [`MockMate`].

use gpui::{px, AnyElement};

mod record;
use super::*;
use crate::titlebar::parts::{glyph, kbd, tip, Btn, Weight};

/// A walk's first mate: its errands, the project's areas, its contract and its record.
#[derive(Clone, Default)]
pub(crate) struct MockMate {
    pub errands: Vec<String>,
    /// What he asked it to remind him of: when, and the words.
    pub reminders: Vec<(String, String)>,
    pub areas: Vec<String>,
    pub contract: Option<ipc::FirstMateContract>,
    /// Its record, his last look at it, and the catch-up's sentence, which the wire does not carry yet.
    pub acts: Vec<ipc::FirstMateAct>,
    pub seen: Option<String>,
    pub catch_up: Option<String>,
    /// Notes he left, as Armada's first mate settled them.
    pub notes: Vec<ipc::FirstMateNote>,
}

impl gpui::Global for MockMate {}

/// Each project's first mate contract as Fleet last answered, to this view or to Settings, so the switch beside its name and
/// the one in Settings always read the same.
#[derive(Default)]
pub(crate) struct MateContracts(pub std::collections::HashMap<String, ipc::FirstMateContract>);

impl gpui::Global for MateContracts {}

/// Keep what Fleet answered for `project`'s contract where both switches read it.
pub(crate) fn contract_kept(project: &str, contract: &ipc::FirstMateContract, cx: &mut App) {
    cx.default_global::<MateContracts>().0.insert(project.to_string(), contract.clone());
    cx.refresh_windows();
}

pub(crate) struct MateView {
    list: gpui::WeakEntity<JobsList>,
    session: SharedString,
    focus: FocusHandle,
    /// Its open errands as Fleet last answered, read each time the view opens, and the reminders he asked it for.
    errands: Vec<ipc::Errand>,
    _errands: Option<gpui::Task<()>>,
    reminders: Vec<ipc::FirstMateReminder>,
    _reminders: Option<gpui::Task<()>>,
    log: record::Record,
    /// Its contract as Fleet last answered, read each time the view opens.
    held_contract: Option<ipc::FirstMateContract>,
    _contract: Option<gpui::Task<()>>,
    /// The Settings first mate page Does on its own draws, its own copy on the same Fleet, and how wide its pane drew it.
    mirror: Entity<crate::settings::overlay::SettingsOverlay>,
    wide: std::rc::Rc<std::cell::Cell<gpui::Pixels>>,
    _subs: Vec<Subscription>,
}

impl MateView {
    pub(super) fn new(list: &Entity<JobsList>, session: SharedString, fleet: Option<Entity<FleetConnection>>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Switched on from here, it runs as a new session: the view moves to it, so its thread starts where he is looking.
        let watch = cx.observe(list, |this: &mut MateView, list, cx| {
            let live = list.read(cx).mate_session().map(|one| SharedString::from(one.id.as_str().to_string()));
            if let Some(live) = live.filter(|live| *live != this.session) {
                let shown = list.read(cx).mate_view().is_some_and(|view| view == cx.entity());
                this.session = live.clone();
                if shown {
                    list.update(cx, |list, cx| {
                        list.opened = Some(live);
                        cx.notify();
                    });
                }
            }
            cx.notify();
        });
        let wire = match fleet {
            Some(fleet) => crate::settings::wire::Wire::Live(fleet),
            None => crate::settings::wire::Wire::Mock(Box::new(crate::settings::mock::MockFleet::new())),
        };
        let mirror = cx.new(|cx| crate::settings::overlay::SettingsOverlay::new(wire, window, cx));
        let redraw = cx.observe(&mirror, |_, _, cx| cx.notify());
        MateView {
            list: list.downgrade(),
            session,
            focus: cx.focus_handle(),
            errands: Vec::new(),
            _errands: None,
            reminders: Vec::new(),
            _reminders: None,
            log: record::Record::new(window, cx),
            held_contract: None,
            _contract: None,
            mirror,
            wide: std::rc::Rc::new(std::cell::Cell::new(px(0.))),
            _subs: vec![watch, redraw],
        }
    }

    pub(super) fn focus(&self) -> &FocusHandle {
        &self.focus
    }

    fn mock(cx: &App) -> Option<MockMate> {
        cx.try_global::<MockMate>().cloned()
    }

    fn record<'a>(&self, cx: &'a App) -> Option<&'a SessionRecord> {
        let list = self.list.upgrade()?;
        list.read(cx).mates.iter().find(|one| one.id.as_str() == self.session.as_ref())
    }

    /// The project's areas for the chips: a walk's, else the areas of its items in their order.
    fn areas(&self, cx: &App) -> Vec<String> {
        if let Some(mock) = Self::mock(cx) {
            return mock.areas;
        }
        let mut areas: Vec<String> = Vec::new();
        for area in self.record(cx).into_iter().flat_map(|record| record.waiting_for.iter()).filter_map(|item| item.area.clone()) {
            if !areas.contains(&area) {
                areas.push(area);
            }
        }
        areas
    }

    fn contract(&self, cx: &App) -> Option<ipc::FirstMateContract> {
        let kept = || Some(self.project_of(cx)?).and_then(|project| cx.try_global::<MateContracts>()?.0.get(&project).cloned());
        Self::mock(cx).and_then(|mock| mock.contract).or_else(kept).or_else(|| self.held_contract.clone())
    }

    fn project_of(&self, cx: &App) -> Option<String> {
        self.list.upgrade()?.read(cx).project.clone()
    }

    /// Whether the first mate runs, as its contract says; None before Fleet has answered.
    pub(crate) fn runs(&self, cx: &App) -> Option<bool> {
        self.contract(cx).map(|contract| contract.on)
    }

    /// The switch beside its name: the contract with `on` flipped, saved as Settings saves it, as his own act. It is drawn
    /// flipped at once; Fleet's answer replaces it, and a refusal reads the contract again.
    pub(crate) fn flip_runs(&mut self, cx: &mut Context<Self>) {
        let Some(mut contract) = self.contract(cx) else { return };
        contract.on = !contract.on;
        if cx.has_global::<MockMate>() {
            cx.update_global::<MockMate, _>(|mock, _| mock.contract = Some(contract.clone()));
            cx.notify();
            return;
        }
        let Some(list) = self.list.upgrade() else { return };
        let (Some(project), Some(port)) = (list.read(cx).project.clone(), list.read(cx).port(cx)) else { return };
        contract_kept(&project, &contract, cx);
        self.held_contract = Some(contract.clone());
        let route = format!("/projects/project/{}/first_mate", crate::link::percent_encoded(&project));
        let body = ipc::encode(&contract).unwrap_or_default();
        let save = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::post(port, &route, body))? {
                (status, bytes) if (200..300).contains(&status) => ipc::decode::<ipc::FirstMateContract>("FirstMateContract", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("POST", &route, status, &bytes).to_string()),
            }
        });
        self._contract = Some(cx.spawn(async move |this, cx| {
            let saved = save.await;
            let _ = this.update(cx, |this, cx| match saved {
                Ok(kept) => {
                    contract_kept(&project, &kept, cx);
                    this.held_contract = Some(kept);
                    cx.notify();
                }
                Err(why) => {
                    Note::warn("the first mate was not switched").field("why", why.as_str()).emit();
                    cx.default_global::<MateContracts>().0.remove(&project);
                    this.read_contract(project.clone(), port, cx);
                }
            });
        }));
        cx.notify();
    }

    /// Read its contract from Fleet, for what it does on its own: he may have changed it in Settings since.
    /// The list hands in its project and port: it is being updated while it opens the view.
    pub(super) fn read_contract(&mut self, project: String, port: u16, cx: &mut Context<Self>) {
        let route = format!("/projects/project/{}/first_mate", crate::link::percent_encoded(&project));
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::get(port, &route))? {
                (200, bytes) => ipc::decode::<ipc::FirstMateContract>("FirstMateContract", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("GET", &route, status, &bytes).to_string()),
            }
        });
        self._contract = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(contract) => {
                    contract_kept(&project, &contract, cx);
                    this.held_contract = Some(contract);
                    cx.notify();
                }
                Err(why) => Note::warn("the first mate's contract was not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// Read its errands from Fleet: it sets and ends them as he talks to it.
    pub(super) fn read_errands(&mut self, project: String, port: u16, cx: &mut Context<Self>) {
        let route = format!("/projects/project/{}/first_mate/errands", crate::link::percent_encoded(&project));
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::get(port, &route))? {
                (200, bytes) => ipc::decode::<ipc::Errands>("Errands", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("GET", &route, status, &bytes).to_string()),
            }
        });
        self._errands = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(errands) => {
                    this.errands = errands.errands.into_iter().filter(|errand| errand.state == ipc::ErrandState::Open).collect();
                    cx.notify();
                }
                Err(why) => Note::warn("the first mate's errands were not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// Read the reminders he asked it for; the wakes it sets itself stay in the Record.
    pub(super) fn read_reminders(&mut self, project: String, port: u16, cx: &mut Context<Self>) {
        let route = format!("/projects/project/{}/first_mate/reminders", crate::link::percent_encoded(&project));
        let read = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            match runtime.block_on(crate::transport::get(port, &route))? {
                (200, bytes) => ipc::decode::<ipc::FirstMateReminders>("FirstMateReminders", &bytes).map_err(|why| why.to_string()),
                (status, bytes) => Err(crate::refusal::Refusal::read("GET", &route, status, &bytes).to_string()),
            }
        });
        self._reminders = Some(cx.spawn(async move |this, cx| {
            let read = read.await;
            let _ = this.update(cx, |this, cx| match read {
                Ok(reminders) => {
                    this.reminders = reminders.reminders.into_iter().filter(|one| one.for_him).collect();
                    cx.notify();
                }
                Err(why) => Note::warn("the first mate's reminders were not read").field("why", why.as_str()).emit(),
            });
        }));
    }

    /// Esc, where no box has the keys, leaves for the list.
    fn key(&mut self, event: &gpui::KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() {
            if let Some(list) = self.list.upgrade() {
                list.update(cx, |list, cx| list.close_mate(window, cx));
            }
            cx.stop_propagation();
        }
    }

    /// The area chips, at the head of Record: a chip brings its area's items to the front of the card over the box.
    fn render_areas(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let areas = self.areas(cx);
        let chosen = self.list.upgrade().and_then(|list| list.read(cx).mate_area().map(str::to_string));
        let chips = areas.into_iter().enumerate().map(|(at, name)| {
            let on = chosen.as_deref() == Some(name.as_str());
            let held = name.clone();
            let operator = look.color(token::OPERATOR);
            labelled(
                div()
                    .id(("mate-area", at))
                    .px(look.length(token::SPACE_3))
                    .rounded_full()
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_XS))
                    .cursor_pointer()
                    .when(on, |chip| chip.bg(look.color(token::OPERATOR_MUTED)).text_color(operator).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))))
                    .when(!on, |chip| chip.text_color(look.color(token::FG_SUBTLE)).hover(|style| style.text_color(look.color(token::FG_DEFAULT))))
                    // A chip brings its area's items to the front of the card; a second press lets go of it.
                    .on_click(cx.listener(move |this, _, _, cx| {
                        let area = (!on).then(|| held.clone());
                        if let Some(list) = this.list.upgrade() {
                            list.update(cx, |list, cx| {
                                list.mate_area = area;
                                cx.notify();
                            });
                        }
                    }))
                    .child(name.clone()),
                Role::Button,
                name,
            )
        }).collect::<Vec<_>>();
        labelled(div().id("mate-areas").flex().flex_wrap().gap(look.length(token::SPACE_1)).children(chips), Role::Group, "Areas")
    }

    /// The Record tab: the area chips over its record.
    pub(crate) fn record_tab(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        div().flex().flex_col().gap(look.length(token::SPACE_3)).child(self.render_areas(cx)).child(self.render_record(cx)).into_any_element()
    }
}

impl MateView {
    /// The Does on its own tab: its errands and his reminders, which the rail held, over the Settings first mate page itself,
    /// drawn as wide as the pane and saved as Settings saves it.
    pub(crate) fn own_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let look = cx.look().clone();
        let heading = |name: &'static str| div().mt(look.length(token::SPACE_3)).mb(look.length(token::SPACE_1)).text_size(look.length(token::TEXT_2XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(look.color(token::FG_MUTED)).child(name);
        let (errands, reminders) = match Self::mock(cx) {
            Some(mock) => (mock.errands, mock.reminders),
            None => (self.errands.iter().map(|errand| errand.words.clone()).collect(), self.reminders.iter().map(|one| (reminded_at(one), one.words.clone())).collect()),
        };
        // The page is laid out for the width the pane drew it at last; a pane that changes width draws it again.
        let wide = self.wide.get();
        let cards = match self.project_of(cx).filter(|_| wide > px(0.)) {
            Some(project) => self.mirror.update(cx, |page, cx| page.mate_in_pane(&project, wide, &look, window, cx)),
            None => Vec::new(),
        };
        let seen = self.wide.clone();
        let me = cx.entity().downgrade();
        let measure = gpui::canvas(
            move |bounds, _, cx| {
                if seen.get() != bounds.size.width {
                    seen.set(bounds.size.width);
                    let _ = me.update(cx, |_, cx| cx.notify());
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        let mirror = self.mirror.clone();
        labelled(
            div()
                .id("mate-on-its-own")
                .relative()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_4))
                // The page's presses answer Enter, Space and the cap's arrows, and Tab walks its stops, as in Settings.
                .on_key_down(move |event: &gpui::KeyDownEvent, window, cx| {
                    if mirror.update(cx, |page, cx| page_key(page, &event.keystroke, window, cx)) {
                        cx.stop_propagation();
                    }
                })
                .child(measure)
                .when(!errands.is_empty() || !reminders.is_empty(), |rail| {
                    rail.child(
                        div()
                            .text_size(look.length(token::TEXT_XS))
                            .child(heading("Errands"))
                            .children(errands.into_iter().map(|words| div().py(px(3.)).text_color(look.color(token::FG_MUTED)).child(words)))
                            // What he asked to be reminded of stands with the errands he handed it, each with its time.
                            .children(reminders.into_iter().map(|(when, words)| {
                                div()
                                    .flex()
                                    .gap(look.length(token::SPACE_2))
                                    .py(px(3.))
                                    .child(div().flex_none().text_color(look.color(token::FG_SUBTLE)).child(when))
                                    .child(div().flex_1().min_w_0().text_color(look.color(token::FG_MUTED)).child(words))
                            })),
                    )
                })
                .children(cards),
            Role::Region,
            "Errands and what it does on its own",
        )
        .into_any_element()
    }
}

/// A key in the pane's copy of the page: Tab and Shift-Tab move along its stops, the rest are its presses' own.
fn page_key(page: &mut crate::settings::overlay::SettingsOverlay, key: &gpui::Keystroke, window: &mut Window, cx: &mut Context<crate::settings::overlay::SettingsOverlay>) -> bool {
    if key.key == "tab" && !key.modifiers.platform && !key.modifiers.control && !key.modifiers.alt {
        let stops = page.mate_stops(cx);
        let Some(at) = stops.iter().position(|stop| stop.is_focused(window)) else { return false };
        let next = if key.modifiers.shift { at.checked_sub(1) } else { Some(at + 1).filter(|next| *next < stops.len()) };
        let Some(next) = next else { return false };
        window.focus(&stops[next], cx);
        return true;
    }
    page.mate_key(key, window, cx)
}

/// When a reminder comes, as the rail says it: a daily one's time, else its next wake in local time, with the day where it
/// is not today.
fn reminded_at(one: &ipc::FirstMateReminder) -> String {
    if let Some(at) = one.daily_at.as_ref().filter(|_| one.daily) {
        return format!("Daily {at}");
    }
    match chrono::DateTime::parse_from_rfc3339(&one.next_at) {
        Ok(at) => {
            let at = at.with_timezone(&chrono::Local);
            if at.date_naive() == chrono::Local::now().date_naive() { at.format("%H:%M").to_string() } else { at.format("%a %H:%M").to_string() }
        }
        Err(_) => one.next_at.clone(),
    }
}

/// An answer posted to Fleet, or its refusal in Fleet's words.
pub(super) async fn post(port: u16, route: &'static str, body: String) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
    match runtime.block_on(crate::transport::post(port, route, body))? {
        (status, _) if (200..300).contains(&status) => Ok(()),
        (status, bytes) => Err(crate::refusal::Refusal::read("POST", route, status, &bytes).to_string()),
    }
}

impl Render for MateView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The Job view on its session, which the list holds: the first mate is the open Job, laid out as one.
        let view = self.list.upgrade().and_then(|list| list.read(cx).job_view.clone());
        labelled(
            div().id("first-mate").key_context("first-mate").track_focus(&self.focus).on_key_down(cx.listener(Self::key)).size_full().children(view),
            Role::Region,
            "First mate",
        )
    }
}

impl JobsList {
    /// The first mate of the project the list is on: its session where Fleet hosts one.
    pub(crate) fn mate_session(&self) -> Option<&SessionRecord> {
        let project = self.project.as_deref()?;
        self.mates.iter().find(|one| one.state == SessionState::Live && one.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(project))
    }

    /// The first mate's area chip he chose: its card brings that area's items first.
    pub(crate) fn mate_area(&self) -> Option<&str> {
        self.mate_area.as_deref()
    }

    /// The first mate's view standing in the right column, where no Job was opened since it opened.
    pub(crate) fn mate_view(&self) -> Option<Entity<MateView>> {
        self.mate.as_ref().filter(|(_, at)| *at == self.picks).map(|(view, _)| view.clone())
    }

    /// The project's first mate, running or not: its live session, else the last it ran as.
    fn mate_of_project(&self) -> Option<&SessionRecord> {
        let project = self.project.as_deref()?;
        self.mate_session().or_else(|| self.mates.iter().filter(|one| one.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(project)).max_by(|a, b| a.started_at.as_str().cmp(b.started_at.as_str())))
    }

    /// ⌘0 or a press on its row: the first mate opens where a Job opens, with the keys on it. Off, it opens on its last thread,
    /// with the switch beside its name reading Off.
    pub(crate) fn open_mate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(session) = self.mate_of_project().map(|one| SharedString::from(one.id.as_str().to_string())) else { return };
        self.board = None;
        let me = cx.entity();
        let view = match self.mate.take().filter(|(view, _)| view.read(cx).session == session) {
            Some((view, _)) => view,
            None => {
                let fleet = self.fleet.clone();
                cx.new(|cx| MateView::new(&me, session.clone(), fleet, window, cx))
            }
        };
        if let (Some(project), Some(port)) = (self.project.clone(), self.port(cx)) {
            view.update(cx, |view, cx| {
                view.read_contract(project.clone(), port, cx);
                view.read_errands(project.clone(), port, cx);
                view.read_reminders(project, port, cx);
            });
        }
        // Record is in front of its right pane, so its acts are read and his last look moves now: once the list is no longer
        // being updated, as Record reads its project from it.
        let record = view.clone();
        cx.defer(move |cx| record.update(cx, |view, cx| view.open_record(cx)));
        // Its Talk is the Job view on its session: the first mate is the open Job, and its thread the one that view draws.
        self.opened = Some(session.clone());
        self.card = None;
        self.picks += 1;
        self.mate = Some((view, self.picks));
        cx.notify();
    }

    /// Esc on the first mate: the keys go back to the list.
    pub(super) fn close_mate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mate = None;
        self.opened = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// The first mate's row over the list: its glyph and name in its colour, a dot while it holds something for him, and ⌘0.
    pub(super) fn render_mate_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(mate) = self.mate_session() else { return self.render_mate_off(cx) };
        let look = cx.look().clone();
        // Past its daily cap it runs and acts on nothing: the row is grey, and still opens it.
        let over_cap = self.mate_capped.is_some();
        // Held on his other Mac and out of reach there: grey too, and its thread opens as far as the link last read it.
        let away = mate.mac.as_deref().filter(|_| crate::pairing::is_unreachable(crate::pairing::macs(cx), mate.mac.as_deref())).map(|id| crate::pairing::macs(cx).iter().find(|one| one.id == id).map_or_else(|| id.to_string(), |one| one.name.clone()));
        let capped = over_cap || away.is_some();
        let operator = look.color(token::OPERATOR);
        let open = self.mate_view().is_some();
        let waiting = !mate.waiting_for.is_empty();
        let name: SharedString = cx.try_global::<MockMate>().and_then(|mock| mock.contract.clone()).map(|contract| contract.name).or_else(|| mate.title.clone()).filter(|name| !name.is_empty()).unwrap_or_else(|| "First mate".to_string()).into();
        let key = crate::keymap::shown("select_first_mate");
        let row = div()
            .id("first-mate-row")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if capped { look.color(token::BORDER_SUBTLE) } else { look.color(token::OPERATOR_EDGE) })
            .when(!capped, |row| row.bg(if open { look.color(token::OPERATOR_MUTED) } else { look.color(token::OPERATOR_FAINT) }))
            .when(capped && open, |row| row.bg(look.color(token::BG_HOVER)))
            .cursor_pointer()
            .hover({
                let over = look.color(if capped { token::BG_HOVER } else { token::OPERATOR_MUTED });
                move |style| style.bg(over)
            })
            .on_click(cx.listener(|this, _, window, cx| this.open_mate(window, cx)))
            .child(glyph("bot", look.length(token::TEXT_SM), if capped { look.color(token::FG_SUBTLE) } else { operator }))
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(if capped { look.color(token::FG_SUBTLE) } else { operator }).child(name.clone()))
            .when_some(away, |row, mac| {
                let said = format!("Kept on {mac}, out of reach");
                row.child(labelled(div().id("first-mate-away").flex_none().child(glyph("unplug", look.length(token::SPACE_4), look.color(token::FG_SUBTLE))).tooltip(tip(said.clone())), Role::Image, said))
            })
            .when(over_cap, |row| {
                row.child(
                    labelled(
                        div().id("first-mate-capped").flex_none().child(glyph("gauge", look.length(token::SPACE_4), look.color(token::FG_SUBTLE))).tooltip(tip("Past today's token cap. Jobs ask you directly until midnight")),
                        Role::Image,
                        "Past today's token cap",
                    ),
                )
            })
            .when(waiting, |row| {
                row.child(
                    labelled(
                        div().id("first-mate-waiting").flex_none().size(px(7.)).rounded_full().bg(look.color(token::STATUS_AWAITING_REVIEW)).tooltip(tip("Something waits on you")),
                        Role::Image,
                        "Something waits on you",
                    ),
                )
            })
            .child(kbd(key, &look));
        Some(div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_2)).child(labelled(row, Role::Button, name)).into_any_element())
    }

    /// The row of a first mate switched off: Fleet ended its session, so the row stays grey and a press opens its settings.
    fn render_mate_off(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let project = self.project.as_deref()?;
        self.mates.iter().find(|one| one.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) == Some(project))?;
        let look = cx.look().clone();
        let said = "First mate, off";
        let row = div()
            .id("first-mate-row")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tooltip(tip("Off. Press to open it; the switch beside its name turns it on"))
            .on_click(cx.listener(|this, _, window, cx| this.open_mate(window, cx)))
            .child(glyph("bot", look.length(token::TEXT_SM), look.color(token::FG_SUBTLE)))
            .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_SUBTLE)).child("First mate"))
            .child(glyph("power-off", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)));
        Some(div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_2)).child(labelled(row, Role::Button, said)).into_any_element())
    }
}

/// The walk's first mate: what Fleet does not serve yet, for scenario `first-mate`, and nothing for any other.
pub(crate) fn begin_mock(scenario: &str, cx: &mut App) {
    if !matches!(scenario, "first-mate" | "leads") {
        if cx.has_global::<MockMate>() {
            cx.remove_global::<MockMate>();
        }
        return;
    }
    use ipc::{FirstMateSwitch as Switch, FirstMateSwitchMode as Mode, FirstMateSwitchName as Name};
    use ipc::FirstMateActOutcome::{Done, Refused};
    cx.set_global(MockMate {
        errands: vec!["Hold #4258 until #4256 lands".into(), "Close stale branches, Fridays".into()],
        reminders: vec![("14:00".into(), "Check the Pocket build on the phone".into())],
        areas: vec!["Bridge".into(), "Fleet".into(), "Pocket".into(), "Docs".into()],
        contract: Some(ipc::FirstMateContract {
            project: "armada".into(),
            on: true,
            switches: vec![
                Switch { name: Name::AnswerSimpleAsks, mode: Mode::Trial },
                Switch { name: Name::NudgeStuckJobs, mode: Mode::Acting },
                Switch { name: Name::FoldDuplicateWork, mode: Mode::Off },
            ],
            ..Default::default()
        }),
        acts: vec![
            act("m7", "2026-11-11T18:00:00Z", "set_hold", None, "Nothing lands on Bridge until the toast pile is in", Done, None, true),
            act("m6", "2026-11-12T07:30:00Z", "tell_session", Some("mock-15"), "Rebase on main", Refused, Some("That Job has ended"), false),
            act("m5", "2026-11-12T08:10:00Z", "start_another_session", Some("mock-05"), "Pocket sign-in on the phone", Done, None, false),
            act("m1", "2026-11-12T10:15:00Z", "approve", Some("mock-02"), "", Done, None, false),
            act("m2", "2026-11-12T10:42:00Z", "tell_session", Some("mock-06"), "Leave the notices on the merge line; the clash is settled.", Done, None, false),
            act("m3", "2026-11-12T11:03:00Z", "pause_session", Some("mock-04"), "", Done, None, false),
            act("m4", "2026-11-12T11:40:00Z", "lift_hold", None, "Hold #4258 until #4256 lands", Done, None, false),
            ipc::FirstMateAct { detail: Some("07:30".into()), ..act("m9", "2026-11-12T11:50:00Z", "set_reminder", None, "Read the nightly build", Done, None, false) },
            ipc::FirstMateAct { detail: Some("queued".into()), ..act("m8", "2026-11-12T12:05:00Z", "settle_start", Some("mock-03"), "Queued past the cap of 4, Push relay", Done, None, false) },
        ],
        seen: Some("2026-11-12T09:00:00Z".into()),
        catch_up: Some("Two landed and nothing failed. One thing waits on you: the merge line clash.".into()),
        notes: vec![
            note("n1", "The toast covers the message box", Some(ipc::NoteOutcome::Job { session_id: "mock-06".into() }), false),
            note("n2", "Settings rows sit too close", Some(ipc::NoteOutcome::Issue { reference: "armada-b71c".into() }), false),
            note("n3", "Pin numbers skip after a done note", Some(ipc::NoteOutcome::Dropped { reason: "Fixed by #4250".into() }), false),
            note("n4", "The merge line chip flickers", None, false),
        ],
    });
}

/// One act of the walk's record.
#[allow(clippy::too_many_arguments)]
fn act(id: &str, at: &str, operation: &str, job: Option<&str>, words: &str, outcome: ipc::FirstMateActOutcome, why: Option<&str>, undone: bool) -> ipc::FirstMateAct {
    ipc::FirstMateAct {
        id: id.into(),
        project: "armada".into(),
        at: at.into(),
        operation: operation.into(),
        job: job.map(str::to_string),
        words: words.into(),
        outcome,
        why: why.map(str::to_string),
        undone_at: undone.then(|| "2026-11-11T19:00:00Z".to_string()),
        detail: None,
    }
}

/// One note of the walk's, as Armada's first mate settled it.
fn note(id: &str, title: &str, outcome: Option<ipc::NoteOutcome>, lapsed: bool) -> ipc::FirstMateNote {
    ipc::FirstMateNote {
        id: id.into(),
        kind: ipc::NoteKind::Annotation,
        title: title.into(),
        words: String::new(),
        session_id: String::new(),
        job_title: String::new(),
        project: Some("armada".into()),
        held_at: "2026-11-12T08:30:00Z".into(),
        lapsed_at: lapsed.then(|| "2026-11-12T08:45:00Z".into()),
        settled: outcome.map(|outcome| ipc::NoteSettled { outcome, at: "2026-11-12T08:35:00Z".into(), by: crate::data_source::get().first_mate().into(), mac: None }),
        mac: None,
        from_mac: None,
    }
}
