//! The Jobs list by feature and by area: a heading for each feature or area the listed Jobs write to, and a Job under every
//! feature its row's `features` names. Over every grouping, each sub project (`list_sub_projects`) heads its Jobs: the ones he
//! picked, and the live Jobs that write to one of its features. A board reads its project's library (`list_features`).

use super::*;

/// How often the libraries are read again at most while a board wants them: one read can take a second.
const EVERY: std::time::Duration = std::time::Duration::from_secs(5);

/// What a heading leads to, beyond its words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Lead {
    /// A feature, by its project and slug: a press opens its board.
    Feature { project: String, slug: String },
    Area,
    /// The Jobs no feature holds, last.
    NoFeature,
    /// A sub project, by its id: a press opens its board.
    SubProject { id: String },
}

impl Lead {
    /// The id the keys carry while they are on a heading that opens a board, which no Job's id can be.
    pub(super) fn stop(&self) -> Option<SharedString> {
        match self {
            Lead::Feature { project, slug } => Some(format!("lead:feature:{project}/{slug}").into()),
            Lead::SubProject { id } => Some(format!("lead:sub:{id}").into()),
            Lead::Area | Lead::NoFeature => None,
        }
    }
}

/// What the boards read: each listed project's library, as Fleet last answered, and the sub projects.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Leads {
    pub(super) libraries: Vec<ipc::FeatureLibrary>,
    /// Every sub project Fleet keeps, oldest first.
    pub(super) subs: Vec<ipc::SubProject>,
}

/// One feature as a heading stands for it.
pub(super) struct Shelf<'a> {
    pub key: String,
    pub title: &'a str,
    pub area_key: String,
    pub area_title: &'a str,
    pub project: &'a str,
    pub slug: &'a str,
    pub jobs: Vec<&'a str>,
}

/// Every feature the Jobs write to, from their rows, in the libraries' order: project by project, area by area.
pub(super) fn shelves<'a>(jobs: impl IntoIterator<Item = &'a SessionRecord>) -> Vec<Shelf<'a>> {
    let mut out: Vec<(&ipc::SessionFeature, Shelf<'a>)> = Vec::new();
    for job in jobs {
        for feature in &job.features {
            match out.iter_mut().find(|(held, _)| held.project == feature.project && held.slug == feature.slug) {
                Some((_, shelf)) => shelf.jobs.push(job.id.as_str()),
                None => out.push((
                    feature,
                    Shelf {
                        key: format!("feature:{}/{}", feature.project, feature.slug),
                        title: &feature.title,
                        area_key: format!("area:{}/{}", feature.project, feature.area),
                        area_title: &feature.area_title,
                        project: &feature.project,
                        slug: &feature.slug,
                        jobs: vec![job.id.as_str()],
                    },
                )),
            }
        }
    }
    out.sort_by(|(a, _), (b, _)| (&a.project, a.area_place, &a.area, a.place, &a.slug).cmp(&(&b.project, b.area_place, &b.area, b.place, &b.slug)));
    out.into_iter().map(|(_, shelf)| shelf).collect()
}

/// The titles of the features a Job writes to now, in the libraries' order.
pub(super) fn titles_of(shelves: &[Shelf], job: &str) -> Vec<String> {
    shelves.iter().filter(|shelf| shelf.jobs.contains(&job)).map(|shelf| shelf.title.to_string()).collect()
}

impl Leads {
    /// A feature by its project and slug, with its area's title.
    pub(super) fn feature(&self, project: &str, slug: &str) -> Option<(&ipc::FeatureRow, &str)> {
        let library = self.libraries.iter().find(|library| library.project == project)?;
        library.areas.iter().find_map(|area| area.features.iter().find(|feature| feature.slug == slug).map(|feature| (feature, area.title.as_str())))
    }
}

impl Leads {
    /// A sub project's Jobs among `listed`: the ones he picked, in his order, then each live one that writes to one of its
    /// features now, with that feature's title.
    pub(super) fn members<'a>(&self, sub: &ipc::SubProject, listed: &[&'a SessionRecord]) -> Vec<(&'a SessionRecord, Option<String>)> {
        let mut out: Vec<(&'a SessionRecord, Option<String>)> =
            sub.jobs.iter().filter_map(|id| listed.iter().find(|job| job.id == *id)).map(|job| (*job, None)).collect();
        for job in listed.iter().filter(|job| job.state == SessionState::Live) {
            if out.iter().any(|(held, _)| held.id == job.id) || sub.orchestrator.as_ref() == Some(&job.id) {
                continue;
            }
            if let Some(feature) = job.features.iter().find(|feature| feature.project == sub.project && sub.features.contains(&feature.slug)) {
                out.push((*job, Some(feature.title.clone())));
            }
        }
        out
    }

    /// The titles of a sub project's features, as its library names them now, else as a Job writing to one names it.
    pub(super) fn feature_titles(&self, sub: &ipc::SubProject, jobs: &[SessionRecord]) -> Vec<String> {
        let written = |slug: &str| jobs.iter().flat_map(|job| &job.features).find(|feature| feature.project == sub.project && feature.slug == slug).map(|feature| feature.title.clone());
        sub.features.iter().filter_map(|slug| self.feature(&sub.project, slug).map(|(feature, _)| feature.title.clone()).or_else(|| written(slug))).collect()
    }
}

/// A sub project's orchestrator among `listed`, where Fleet started one and it is listed.
pub(super) fn orchestrator_of<'a>(sub: &ipc::SubProject, listed: &[&'a SessionRecord]) -> Option<&'a SessionRecord> {
    let id = sub.orchestrator.as_ref()?;
    listed.iter().copied().find(|job| job.id == *id)
}

/// A sub project's heading: his goal, else its name where it was kept before goals had words of their own.
pub(super) fn heading_of(sub: &ipc::SubProject) -> SharedString {
    if sub.goal.trim().is_empty() { sub.name.clone() } else { sub.goal.clone() }.into()
}

/// What a sub project is called: his goal's first line. There is no name box, so the goal names it.
fn name_of(goal: &str) -> String {
    goal.trim().lines().next().unwrap_or_default().trim().to_string()
}

/// The Goal met? item a sub project's orchestrator holds now, with what it carries, where it holds one.
pub(super) fn goal_met_of<'a>(sub: &ipc::SubProject, jobs: &'a [SessionRecord]) -> Option<(&'a SessionRecord, &'a ipc::WaitingItem, &'a ipc::GoalMet)> {
    let orchestrator = jobs.iter().find(|job| sub.orchestrator.as_ref() == Some(&job.id))?;
    orchestrator.waiting_for.iter().find_map(|item| {
        let met = item.goal_met.as_ref().filter(|met| item.source == WaitingSource::GoalMet && met.sub_project == sub.id)?;
        Some((orchestrator, item, met))
    })
}

/// Whether a sub project's orchestrator asks him Goal met? now.
pub(super) fn asks_goal_met(sub: &ipc::SubProject, orchestrator: &SessionRecord) -> bool {
    orchestrator.waiting_for.iter().any(|item| item.source == WaitingSource::GoalMet && item.goal_met.as_ref().is_some_and(|met| met.sub_project == sub.id))
}

/// What an orchestrator is doing, past what it asks him: what it says it is doing, else what it has done so far.
pub(super) fn doing_of(job: &SessionRecord) -> Option<String> {
    let line = job.activity.as_ref().and_then(|activity| activity.now.clone().or_else(|| activity.said.clone())).or_else(|| job.so_far.clone())?;
    Some(crate::job_view::plain_of(&line)).filter(|line| !line.is_empty())
}

/// The muted line of a joined row: the feature that brought it in.
pub(super) fn joined(title: &str) -> SharedString {
    format!("Joined: it writes to {title}").into()
}

/// The muted line of a row under feature `under`: the other features the Job writes to now. None where it writes to no other.
pub(super) fn also_under(titles: &[String], under: &str) -> Option<SharedString> {
    let others: Vec<&str> = titles.iter().map(String::as_str).filter(|title| *title != under).collect();
    (!others.is_empty()).then(|| format!("Also under {}", others.join(", ")).into())
}

impl JobsList {
    /// Whether the list draws anything read from the libraries now: a feature's or a sub project's board. The headings draw
    /// from the Jobs' own rows.
    fn wants_features(&self) -> bool {
        self.board().is_some()
    }

    /// The projects of the Jobs Fleet serves live, by id, each once.
    fn lead_projects(&self) -> Vec<String> {
        let mut projects: Vec<String> =
            self.jobs.iter().filter(|job| job.state == SessionState::Live).filter_map(|job| self.names.project_of(job)).map(str::to_string).collect();
        projects.sort();
        projects.dedup();
        projects
    }

    /// Read the sub projects again, and the libraries where a board draws from them, no sooner than [`EVERY`] after the last
    /// read and never two at once. `now` reads at once, as a new grouping or a board opening does.
    pub(super) fn refresh_leads(&mut self, now: bool, cx: &mut Context<Self>) {
        if self.leads_read.is_some() || self.fleet.is_none() {
            return;
        }
        if !now && self.leads_at.is_some_and(|at| at.elapsed() < EVERY) {
            return;
        }
        let Some(port) = self.port(cx) else { return };
        let projects = if self.wants_features() { self.lead_projects() } else { Vec::new() };
        self.leads_at = Some(std::time::Instant::now());
        let subs = crate::settings::wire::request::<ipc::SubProjects>(port, crate::settings::wire::Ask::Get("/sub_projects".into()), "SubProjects", cx);
        let reads: Vec<_> = projects.iter().map(|project| (project.clone(), crate::features::wire::library(port, project, cx))).collect();
        let read_any = !reads.is_empty();
        self.leads_read = Some(cx.spawn(async move |this, cx| {
            let subs = match subs.await {
                Ok(held) => Some(held.sub_projects),
                Err(why) => {
                    Note::warn("the sub projects were not read").field("why", why.said).emit();
                    None
                }
            };
            let mut libraries = Vec::new();
            for (_, read) in reads {
                match read.await {
                    Ok(library) => libraries.push(library),
                    Err(why) => Note::warn("a project's features were not read").field("why", why.said).emit(),
                }
            }
            let _ = this.update(cx, |this, cx| {
                this.leads_read = None;
                if let Some(subs) = subs {
                    this.hold_subs(subs, cx);
                }
                if read_any {
                    this.hold_read(libraries, cx);
                }
            });
        }));
    }

    /// The sub projects Fleet answered: the list draws from them, where they changed.
    pub(crate) fn hold_subs(&mut self, subs: Vec<ipc::SubProject>, cx: &mut Context<Self>) {
        if self.leads.subs != subs {
            self.leads.subs = subs;
            self.relist(cx);
        }
    }

    /// What a read brought: a project not answered keeps the library held for it.
    pub(crate) fn hold_read(&mut self, mut libraries: Vec<ipc::FeatureLibrary>, cx: &mut Context<Self>) {
        // A project not answered keeps the library held for it: its read failed, or it has no live Job left to read for,
        // and a board open on one of its features still draws it. Headings come from the listed Jobs, so a kept library
        // of a project with none draws nothing.
        let kept: Vec<_> = self.leads.libraries.iter().filter(|held| libraries.iter().all(|library| library.project != held.project)).cloned().collect();
        libraries.extend(kept);
        self.hold_libraries(libraries, cx);
    }

    /// The libraries Fleet answered: the list draws from them, where they changed.
    pub(crate) fn hold_libraries(&mut self, libraries: Vec<ipc::FeatureLibrary>, cx: &mut Context<Self>) {
        if self.leads.libraries != libraries {
            self.leads.libraries = libraries;
            self.relist(cx);
        }
    }
}

impl JobsList {
    /// A feature's, an area's, No feature's or a sub project's heading: the list's own heading look, a feature's with the
    /// `layers` glyph, a sub project's with `folder-tree` in the accent, an area's with the dot, and no count.
    pub(super) fn render_lead(&self, at: usize, head: &Head, cx: &mut Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let name = head.name.clone();
        let glyph = |name: &str, ink: crate::look::Token| svg().path(icon_path(name)).flex_none().size(look.length(token::SPACE_3)).text_color(look.color(ink)).into_any_element();
        let sub = matches!(head.lead, Some(Lead::SubProject { .. }));
        let mark: gpui::AnyElement = match head.lead {
            Some(Lead::Feature { .. }) => glyph("layers", token::FG_MUTED),
            Some(Lead::SubProject { .. }) => glyph("boxes", token::ACCENT),
            _ => div().flex_none().size(look.length(token::SPACE_2)).rounded_full().bg(look.color(token::STATUS_NOT_STARTED)).into_any_element(),
        };
        let lead = head.lead.clone().filter(|lead| lead.stop().is_some());
        let focused = lead.as_ref().and_then(Lead::stop).is_some_and(|stop| self.focused.as_ref() == Some(&stop));
        let hovered = look.color(token::BG_HOVER);
        let line = group_line(look, at == 0)
            .id(("lead", at))
            .gap(look.length(token::SPACE_2))
            .rounded_t(look.length(token::RADIUS_MD))
            .when(sub, |line| line.text_color(look.color(token::ACCENT)))
            .when(focused, |line| line.bg(hovered))
            .child(mark)
            .child(div().min_w_0().truncate().child(name.clone()));
        // A feature's or a sub project's heading opens its board.
        let line = match lead {
            Some(lead) => line.cursor_pointer().hover(move |style| style.bg(hovered)).on_click(cx.listener(move |this, _, window, cx| this.open_board(lead.clone(), window, cx))),
            None => line,
        };
        labelled(line, Role::Heading, name).into_any_element()
    }

    /// A sub project's head where its orchestrator is listed: a card in the accent's tint with a hairline all round. The tower
    /// and his goal; Orchestrator and what it is doing; its state, and Goal met? in amber while it asks. The keys reach it as a
    /// row, ↵ opens the orchestrator and a right press opens its menu; a press opens the sub project's board.
    pub(super) fn render_head(&self, at: usize, row: &Row, heads: &Heads, cx: &mut Context<Self>) -> gpui::AnyElement {
        let look = cx.look();
        let tip = crate::titlebar::parts::tip;
        let accent = look.color(token::ACCENT);
        let small = look.length(token::SPACE_3);
        let focused = self.focused.as_ref() == Some(&row.id) && !row.again;
        let lit = focused || self.opened.as_ref() == Some(&row.id) || self.selected.contains(&row.id);
        let chip = |id: String, hue: gpui::Hsla, glyph: Option<&'static str>, said: SharedString, tooltip: SharedString| {
            labelled(
                div()
                    .id(SharedString::from(id))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_1))
                    .h(look.length(token::H_BADGE))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_SM))
                    .bg(hue.opacity(HULL * 2.))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(hue)
                    .children(glyph.map(|glyph| svg().path(icon_path(glyph)).flex_none().size(small).text_color(hue)))
                    .child(said.clone())
                    .tooltip(tip(tooltip)),
                Role::Status,
                said,
            )
        };
        let state = match row.mark {
            _ if row.paused => Some(("circle-pause", SharedString::from("Paused"), token::FG_MUTED)),
            Some(mark) => {
                let (glyph, said) = glyph_of(mark.state, row.pr.as_deref());
                Some((glyph, said, hue_of(mark.state)))
            }
            None => None,
        };
        let state = state.map(|(glyph, said, hue)| chip(format!("head-state-{}", row.id), look.color(hue), Some(glyph), said.clone(), said));
        let asks = heads.asks.then(|| chip(format!("head-goal-met-{}", row.id), look.color(token::STATUS_AWAITING_REVIEW), None, "Goal met?".into(), "Waits on you: Goal met?".into()));
        let tower = labelled(
            div().id(SharedString::from(format!("orchestrator-{}", row.id))).flex_none().child(svg().path(icon_path(ORCHESTRATOR_GLYPH)).size(look.length(token::SPACE_4)).text_color(accent)).tooltip(crate::titlebar::parts::tip(ORCHESTRATOR_SAID)),
            Role::Image,
            ORCHESTRATOR_SAID,
        );
        let store = Rc::clone(&self.bounds);
        let kept = row.id.clone();
        let (pressed, menu_on) = (row.id.clone(), row.id.clone());
        let lead = Lead::SubProject { id: heads.sub.clone() };
        let ground = look.color(if lit { token::ACCENT_MUTED } else { token::ACCENT_FAINT });
        let hovered = look.color(token::ACCENT_MUTED);
        let card = div()
            .id(SharedString::from(format!("head-{}", row.id)))
            .relative()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .py(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(accent)
            .bg(ground)
            .cursor_pointer()
            .hover(move |style| style.bg(hovered))
            .when(!row.again, |card| card.child(canvas(move |bounds, _, _| { store.borrow_mut().insert(kept, bounds); }, |_, _, _, _| {}).absolute().top_0().left_0().size_full()))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(tower)
                    .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight::SEMIBOLD).text_color(look.color(token::FG_DEFAULT)).child(heads.goal.clone())),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_XS))
                    .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(accent).child("Orchestrator"))
                    .children(row.now.clone().map(|now| div().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(now))),
            )
            .when(state.is_some() || asks.is_some(), |card| card.child(div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_1)).children(state).children(asks)))
            .on_mouse_down(MouseButton::Right, cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                this.focused = Some(menu_on.clone());
                this.open_menu(menu_on.clone(), event.position, false, window, cx);
            }))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                this.focused = Some(pressed.clone());
                window.focus(&this.focus, cx);
                let keys = event.modifiers();
                // ⌘ and ⇧ pick, as on a row; a plain press opens the board, as the heading's did.
                if keys.platform {
                    this.toggle_selected(&pressed, cx);
                } else if keys.shift {
                    this.select_range(&pressed, cx);
                } else {
                    this.clear_selection(cx);
                    this.anchor = Some(pressed.clone());
                    this.open_board(lead.clone(), window, cx);
                }
                cx.notify();
            }));
        let name: SharedString = format!("{}, Orchestrator", heads.goal).into();
        div().flex_none().flex().when(at > 0, |line| line.mt(look.length(token::SPACE_4))).child(labelled(card, Role::Row, name)).into_any_element()
    }
}

impl JobsList {
    /// ⇧S on the row under the keys, or on the selection where that row is in it.
    pub(super) fn on_start_sub_project(&mut self, _: &StartSubProject, window: &mut Window, cx: &mut Context<Self>) {
        match self.focused.clone().filter(|id| self.selectable(id)) {
            Some(id) => {
                self.open_name_sheet(self.reached_by(&id), window, cx);
            }
            None => cx.propagate(),
        }
    }

    /// The sheet that asks the goal for these Jobs, centred over the window.
    pub(crate) fn open_name_sheet(&mut self, ids: Vec<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<SharedString> = ids.into_iter().filter(|id| self.record(id).is_some_and(|job| job.state == SessionState::Live)).collect();
        if ids.is_empty() {
            return;
        }
        self.open_sheet(name_sheet::For::Start(ids), window, cx);
    }

    /// Whether a Job can be turned into an orchestrator: it runs, and coordinates no open sub project already.
    pub(super) fn can_orchestrate(&self, id: &str) -> bool {
        let live = self.record(id).is_some_and(|job| job.state == SessionState::Live && !crate::move_to_mac::moved(job));
        live && !self.leads.subs.iter().any(|sub| sub.ended_at.is_none() && sub.orchestrator.as_ref().is_some_and(|one| one.as_str() == id))
    }

    /// The same sheet for Turn into orchestrator: one Job, and the goal it is to coordinate a sub project toward.
    pub(crate) fn open_goal_sheet(&mut self, id: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if self.can_orchestrate(&id) {
            self.open_sheet(name_sheet::For::Turn(id), window, cx);
        }
    }

    fn open_sheet(&mut self, purpose: name_sheet::For, window: &mut Window, cx: &mut Context<Self>) {
        self.card = None;
        let list = cx.weak_entity();
        let sheet = cx.new(|cx| name_sheet::NameSheet::new(list, purpose, window, cx));
        let dismissed = cx.subscribe_in(&sheet, window, |this, shut, _: &DismissEvent, window, cx| {
            if this.naming.as_ref().is_some_and(|(open, _)| open == shut) {
                this.naming = None;
            }
            window.focus(&this.focus, cx);
            cx.notify();
        });
        self.naming = Some((sheet, dismissed));
        cx.notify();
    }

    /// The naming sheet while it is open, for a test.
    #[cfg(test)]
    pub(crate) fn name_sheet(&self) -> Option<Entity<name_sheet::NameSheet>> {
        self.naming.as_ref().map(|(sheet, _)| sheet.clone())
    }

    /// What Start it sends: the project of the first Job, the goal in his words and the name it gives, and the Jobs in his order.
    pub(super) fn sub_project_body(&self, ids: &[SharedString], goal: &str) -> ipc::StartSubProject {
        let project = self.project_of_ids(ids);
        ipc::StartSubProject { project, name: name_of(goal), goal: goal.trim().to_string(), jobs: ids.iter().map(|id| ipc::SessionId::carried(id.to_string())).collect() }
    }

    /// The project of the first of these Jobs that stands in one, by id, else none.
    fn project_of_ids(&self, ids: &[SharedString]) -> String {
        ids.iter().filter_map(|id| self.record(id)).find_map(|job| self.names.project_of(job)).unwrap_or_default().to_string()
    }

    /// Start a sub project of these Jobs toward his goal. A live Fleet keeps it and the heading stands on its answer; a refusal
    /// comes back in Fleet's words. On mock data the list keeps it itself, as a walk's stand-in for Fleet's yes. The selection is
    /// let go.
    pub(crate) fn start_sub_project(&mut self, ids: &[SharedString], goal: &str, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let body = self.sub_project_body(ids, goal);
        if self.fleet.is_none() {
            let features = shelves(&self.jobs).into_iter().filter(|shelf| shelf.project == body.project && body.jobs.iter().any(|id| shelf.jobs.contains(&id.as_str()))).map(|shelf| shelf.slug.to_string()).collect();
            let sub = ipc::SubProject {
                id: format!("mock-sub-{}", self.leads.subs.len() + 1),
                project: body.project,
                name: body.name,
                goal: body.goal,
                jobs: body.jobs,
                features,
                orchestrator: None,
                started_at: ipc::Instant::carried(chrono::Utc::now().to_rfc3339()),
                ended_at: None,
            };
            self.hold_sub(sub, cx);
            self.clear_selection(cx);
            return Task::ready(Ok(()));
        }
        let Some(port) = self.port(cx) else { return Task::ready(Err("Fleet is not connected".into())) };
        let sent = crate::settings::wire::request::<ipc::SubProject>(port, crate::settings::wire::Ask::Post("/sub_projects".into(), crate::settings::wire::body(&body)), "SubProject", cx);
        cx.spawn(async move |this, cx| match sent.await {
            Ok(sub) => {
                let _ = this.update(cx, |this, cx| {
                    this.hold_sub(sub, cx);
                    this.clear_selection(cx);
                });
                Ok(())
            }
            Err(why) => Err(why.said),
        })
    }

    /// Turn into orchestrator: this running Job coordinates a new sub project toward his goal, and Fleet moves its own work to a
    /// new first Job under it. A refusal comes back in Fleet's words. On mock data the list keeps a sub project of none but it.
    pub(crate) fn turn_into_orchestrator(&mut self, id: &SharedString, goal: &str, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        let body = ipc::TurnIntoOrchestrator { project: self.project_of_ids(std::slice::from_ref(id)), session_id: ipc::SessionId::carried(id.to_string()), goal: goal.trim().to_string() };
        if self.fleet.is_none() {
            let sub = ipc::SubProject {
                id: format!("mock-sub-{}", self.leads.subs.len() + 1),
                project: body.project,
                name: name_of(&body.goal),
                goal: body.goal,
                jobs: Vec::new(),
                features: Vec::new(),
                orchestrator: Some(body.session_id),
                started_at: ipc::Instant::carried(chrono::Utc::now().to_rfc3339()),
                ended_at: None,
            };
            self.hold_sub(sub, cx);
            return Task::ready(Ok(()));
        }
        let Some(port) = self.port(cx) else { return Task::ready(Err("Fleet is not connected".into())) };
        let sent = crate::settings::wire::request::<ipc::SubProject>(port, crate::settings::wire::Ask::Post(ORCHESTRATOR.into(), crate::settings::wire::body(&body)), "SubProject", cx);
        cx.spawn(async move |this, cx| match sent.await {
            Ok(sub) => {
                let _ = this.update(cx, |this, cx| this.hold_sub(sub, cx));
                Ok(())
            }
            Err(why) => Err(why.said),
        })
    }

    /// Agree (choice 0) or Not yet (1) on a sub project's Goal met? card: `answer_waiting` on its orchestrator's item. Agree folds
    /// the sub project away at once. A refusal comes back in Fleet's words. On mock data the list settles it itself.
    pub(crate) fn answer_goal(&mut self, sub: &str, job: &str, item: &str, choice: u32, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        if self.fleet.is_none() {
            self.goal_answered(sub, job, item, choice, cx);
            return Task::ready(Ok(()));
        }
        let Some(port) = self.port(cx) else { return Task::ready(Err("Fleet is not connected".into())) };
        let answer = ipc::AnswerWaiting { session_id: ipc::SessionId::carried(job), item_id: item.to_string(), choice: Some(choice), text: None, mode: None, fixed: None, extras: Default::default() };
        let body = crate::settings::wire::body(&answer);
        let sent = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            runtime.block_on(crate::transport::post(port, ANSWER, body))
        });
        let (sub, job, item) = (sub.to_string(), job.to_string(), item.to_string());
        cx.spawn(async move |this, cx| {
            match sent.await {
                Ok((status, _)) if (200..300).contains(&status) => {}
                Ok((status, bytes)) => return Err(crate::refusal::Refusal::read("POST", ANSWER, status, &bytes).to_string()),
                Err(why) => return Err(why),
            }
            let _ = this.update(cx, |this, cx| this.goal_answered(&sub, &job, &item, choice, cx));
            Ok(())
        })
    }

    /// A Goal met? answer taken: the card goes from the orchestrator's list, and on Agree the sub project folds away, ahead of
    /// Fleet's next word.
    pub(crate) fn goal_answered(&mut self, sub: &str, job: &str, item: &str, choice: u32, cx: &mut Context<Self>) {
        if let Some(record) = self.jobs.iter_mut().find(|one| one.id.as_str() == job) {
            record.waiting_for.retain(|one| one.id != item);
        }
        if choice == 0 {
            self.leads.subs.retain(|held| held.id != sub);
        }
        self.relist(cx);
        // The board reads the orchestrator's items, which the lines do not carry.
        cx.notify();
    }

    /// A walk's Goal met? answered from the orchestrator's own Needs you: the list the walk plays on settles it as Fleet would.
    pub(crate) fn mock_goal_answered(item: &str, job: &str, choice: u32, cx: &mut App) {
        let Some(list) = cx.try_global::<MockList>().and_then(|held| held.0.upgrade()) else { return };
        let Some(sub) = item.strip_prefix("goal_met:").map(str::to_string) else { return };
        list.update(cx, |list, cx| list.goal_answered(&sub, job, item, choice, cx));
    }

    /// A sub project kept: it heads its Jobs at once, ahead of the next read.
    fn hold_sub(&mut self, sub: ipc::SubProject, cx: &mut Context<Self>) {
        let mut subs = self.leads.subs.clone();
        match subs.iter_mut().find(|held| held.id == sub.id) {
            Some(held) => *held = sub,
            None => subs.push(sub),
        }
        self.hold_subs(subs, cx);
    }
}

/// What a Job waits on now, as its record says it: what it asks of him first, else what keeps it open (a watch, a Job it
/// started, its pull request), else a held item, a slot, a pause, or the state it stands in.
pub(super) fn holds(job: &SessionRecord) -> String {
    if let Some(item) = job.waiting_for.iter().find(|item| item.source != WaitingSource::Done) {
        return match item.source {
            WaitingSource::ReadyToTry => "Ready to try: waits on your Looks good".into(),
            _ => format!("Waits on you: {}", crate::job_view::plain_of(&item.text)),
        };
    }
    if let Some(held) = super::built::held_said(job) {
        return held;
    }
    if let Some(wait) = job.claim_waits.first() {
        return if wait.holder.is_empty() { format!("Waits on {}", wait.item) } else { format!("Waits on {}, held by {}", wait.item, wait.holder) };
    }
    if let Some(wait) = &job.slot_wait {
        return crate::slot_wait::said(wait).to_string();
    }
    if job.hosted.as_ref().is_some_and(|hosted| hosted.paused.is_some()) {
        return "Paused".into();
    }
    mark_of(job).map(|mark| glyph_of(mark.state, None).1.to_string()).unwrap_or_default()
}

impl JobsList {
    /// The heading under the keys, where they are on a feature's or a sub project's.
    pub(super) fn focused_lead(&self) -> Option<Lead> {
        let focused = self.focused.as_ref()?;
        self.lines.iter().find_map(|line| match line {
            Line::Group(head) => head.lead.clone().filter(|lead| lead.stop().as_ref() == Some(focused)),
            _ => None,
        })
    }

    /// Where the keys stand for a heading: a sub project's head card, by its orchestrator's id, else the heading itself.
    fn stop_of(&self, lead: &Lead) -> Option<SharedString> {
        let card = self.lines.iter().find_map(|line| match (line, lead) {
            (Line::Job(row), Lead::SubProject { id }) if row.orchestrator.as_ref().is_some_and(|heads| heads.sub == *id) => Some(row.id.clone()),
            _ => None,
        });
        card.or_else(|| lead.stop())
    }

    /// The board standing in the right column, where no Job was opened since it opened.
    pub(crate) fn board(&self) -> Option<Entity<board::LeadBoard>> {
        self.board.as_ref().filter(|(_, at)| *at == self.picks).map(|(board, _)| board.clone())
    }

    /// Open a feature's or a sub project's board where a Job opens, with the keys on it and its heading under the list's keys.
    pub(super) fn open_board(&mut self, lead: Lead, window: &mut Window, cx: &mut Context<Self>) {
        self.focused = self.stop_of(&lead);
        self.card = None;
        let me = cx.entity();
        let title = self.lines.iter().find_map(|line| match line {
            Line::Group(head) if head.lead.as_ref() == Some(&lead) => Some(head.name.clone()),
            Line::Job(row) => row.orchestrator.as_ref().filter(|heads| matches!(&lead, Lead::SubProject { id } if *id == heads.sub)).map(|heads| heads.goal.clone()),
            _ => None,
        });
        let board = cx.new(|cx| board::LeadBoard::new(&me, lead, title.unwrap_or_default(), cx));
        let keys = board.read(cx).focus().clone();
        self.board = Some((board, self.picks));
        window.focus(&keys, cx);
        self.refresh_leads(true, cx);
        cx.notify();
    }

    /// Esc on a board, or its sub project ungrouped: the board goes and the keys go back to the list.
    pub(super) fn close_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.board = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Ungroup: Fleet drops the sub project and its heading leaves; its Jobs are untouched. A refusal comes back in Fleet's
    /// words. On mock data the list drops it itself.
    pub(super) fn ungroup_sub_project(&mut self, id: &str, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        if self.fleet.is_none() {
            let subs = self.leads.subs.iter().filter(|sub| sub.id != id).cloned().collect();
            self.hold_subs(subs, cx);
            return Task::ready(Ok(()));
        }
        let Some(port) = self.port(cx) else { return Task::ready(Err("Fleet is not connected".into())) };
        let body = crate::settings::wire::body(&ipc::UngroupSubProject { id: id.to_string() });
        let sent = cx.background_executor().spawn(async move {
            let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build().map_err(|why| why.to_string())?;
            runtime.block_on(crate::transport::post(port, UNGROUP, body))
        });
        let id = id.to_string();
        cx.spawn(async move |this, cx| {
            match sent.await {
                Ok((status, _)) if (200..300).contains(&status) => {}
                Ok((status, bytes)) => return Err(crate::refusal::Refusal::read("POST", UNGROUP, status, &bytes).to_string()),
                Err(why) => return Err(why),
            }
            let _ = this.update(cx, |this, cx| {
                let subs = this.leads.subs.iter().filter(|sub| sub.id != id).cloned().collect();
                this.hold_subs(subs, cx);
            });
            Ok(())
        })
    }
}

/// `ungroup_sub_project`'s route.
const UNGROUP: &str = "/sub_projects/ungroup";

/// `turn_into_orchestrator`'s route.
const ORCHESTRATOR: &str = "/sub_projects/orchestrator";

/// `answer_waiting`'s route.
const ANSWER: &str = "/sessions/waiting/answer";
