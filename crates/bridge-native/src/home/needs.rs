//! The Needs you block of the Cockpit's home: a card for each Job of the window's project that waits on him. It reads the Jobs
//! the Jobs list holds, so what it shows is the list's own Needs you, and a press on a card opens that Job. There is no All
//! projects scope (the owner, 1 Dec 2026): another project that needs him is marked in the title bar's switcher instead.

use chrono::{DateTime, Utc};
use gpui::{div, prelude::*, AnyElement, Context, Entity, FontWeight, Render, Role, SharedString, Subscription, Window};
use ipc::{JobLamp, Projects, SessionRecord, SessionState, WaitingSource};

use crate::grid::View;
use crate::jobs::JobsList;
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Look, Token};
use crate::settings::view::{bone, ring_colour};
use crate::titlebar::parts::{glyph, sans, tip};

/// The most of a Job's open items its card says; a Job with more says so and the Job holds the rest.
const LINES: usize = 3;

/// A Job that waits on him, as its card says it.
#[derive(Clone, Debug, PartialEq)]
pub struct NeedCard {
    /// The Job's id, which is what a press opens.
    pub id: String,
    pub title: String,
    /// The project's name, where the Job is in one.
    pub project: Option<String>,
    /// What it waits for, oldest first, at most [`LINES`].
    pub lines: Vec<String>,
    /// More is owed than the lines say.
    pub more: bool,
    /// When it began to wait, as RFC 3339.
    pub since: Option<String>,
}

impl NeedCard {
    /// The name VoiceOver reads: the Job, and what it waits for first.
    pub fn name(&self) -> String {
        match self.lines.first() {
            Some(line) => format!("{}, {line}", self.title),
            None => self.title.clone(),
        }
    }
}

/// The project a Job is in: the one Fleet says it was started for, else the first that holds its repository.
fn project_of<'a>(job: &SessionRecord, projects: Option<&'a Projects>) -> Option<&'a ipc::Project> {
    let all = projects?.projects.as_slice();
    match job.hosted.as_ref().and_then(|hosted| hosted.project.as_deref()) {
        Some(id) => all.iter().find(|one| one.id == id),
        None => job.manifest_id.as_ref().and_then(|manifest| all.iter().find(|one| one.members.iter().any(|member| member.manifest_id.as_str() == manifest.as_str()))),
    }
}

/// Whether a Job waits on him as the Jobs list's Needs you has it, which leaves out a Job he snoozed.
fn waits_on_him(job: &SessionRecord) -> bool {
    !job.operator && job.state == SessionState::Live && job.snoozed_until.is_none() && job.mark.is_some_and(|mark| mark.lamp == JobLamp::Needs)
}

/// The Jobs waiting on him, longest first. `selected` narrows to the window's project; `lone`, a repository in no project the
/// window is on by the id a Job names it by, narrows to that repository's Jobs that are in no project, as the Jobs list does.
pub fn needing(jobs: &[SessionRecord], projects: Option<&Projects>, selected: Option<&str>, lone: Option<&str>) -> Vec<NeedCard> {
    let mut cards: Vec<NeedCard> = jobs
        .iter()
        .filter(|job| waits_on_him(job))
        .filter_map(|job| {
            let project = project_of(job, projects);
            if selected.is_some_and(|id| project.map(|one| one.id.as_str()) != Some(id)) {
                return None;
            }
            if lone.is_some_and(|id| project.is_some() || job.manifest_id.as_ref().map(|at| at.as_str()) != Some(id)) {
                return None;
            }
            let open: Vec<&ipc::WaitingItem> = job.waiting_for.iter().filter(|item| item.source != WaitingSource::Done).collect();
            Some(NeedCard {
                id: job.id.as_str().to_string(),
                title: crate::jobs::titled(job.title.as_deref()),
                project: project.map(|one| one.name.clone()),
                lines: open.iter().take(LINES).map(|item| item.text.clone()).collect(),
                more: open.len() > LINES,
                since: open.iter().map(|item| item.since.as_str()).min().map(str::to_string),
            })
        })
        .collect();
    // RFC 3339 in one zone sorts as the instants do; a Job with nothing dated stands last.
    cards.sort_by(|a, b| match (&a.since, &b.since) {
        (Some(a), Some(b)) => a.cmp(b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    });
    cards
}

/// The projects with a Job waiting on him, by Fleet's id, in the order their Jobs stand: each project [`needing`] would draw a
/// card in. The title bar's switcher marks them.
pub fn projects_needing(jobs: &[SessionRecord], projects: Option<&Projects>) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for one in jobs.iter().filter(|job| waits_on_him(job)).filter_map(|job| project_of(job, projects)) {
        if !ids.contains(&one.id) {
            ids.push(one.id.clone());
        }
    }
    ids
}

/// `4m`, `3h`, `2d`: how long since `at`, as RFC 3339.
fn age(at: &str, now: DateTime<Utc>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(at).ok()?;
    let minutes = (now - then.with_timezone(&Utc)).num_minutes().max(0);
    Some(match minutes {
        0 => "now".into(),
        1..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    })
}

pub struct NeedsCards {
    list: Entity<JobsList>,
    /// The project the title bar is on, by Fleet's id.
    selected: Option<String>,
    /// The repository in no project the title bar is on instead, by the id a Job names it by.
    lone: Option<String>,
    cards: Vec<NeedCard>,
    /// Fleet has not yet said which Jobs there are.
    reading: bool,
    /// Cards, or a line to a Job.
    view: View,
    _subs: Vec<Subscription>,
}

impl NeedsCards {
    pub fn new(list: Entity<JobsList>, cx: &mut Context<Self>) -> Self {
        let mut subs = vec![cx.observe(&list, |this, _, cx| this.refresh(cx))];
        if let Some(bar) = crate::titlebar::live(cx) {
            subs.push(cx.observe(&bar, |this, _, cx| this.refresh(cx)));
        }
        let mut this = NeedsCards { list, selected: None, lone: None, cards: Vec::new(), reading: false, view: View::Cards, _subs: subs };
        this.refresh(cx);
        this
    }

    /// Cards or lines, as the layout keeps it. Anything but a list is cards.
    pub fn set_view(&mut self, view: View, cx: &mut Context<Self>) {
        let view = if view == View::List { View::List } else { View::Cards };
        if view != self.view {
            self.view = view;
            cx.notify();
        }
    }

    /// The project the title bar is on, where there is no bar to say it.
    pub fn select_project(&mut self, project: Option<String>, cx: &mut Context<Self>) {
        if project != self.selected {
            self.selected = project;
            self.refresh(cx);
        }
    }

    /// The cards as drawn now.
    pub fn cards(&self) -> &[NeedCard] {
        &self.cards
    }

    /// Work the cards out again and redraw only if they moved: the Jobs list changes far more often than who waits on him.
    fn refresh(&mut self, cx: &mut Context<Self>) {
        if let Some(bar) = crate::titlebar::live(cx) {
            let face = &bar.read(cx).face;
            self.selected = face.scoped_project().map(str::to_string);
            self.lone = face.lone_repository().map(str::to_string);
        }
        let list = self.list.read(cx);
        let (projects, reading) = match list.fleet() {
            Some(fleet) => {
                let held = fleet.read(cx).held();
                (held.projects.clone(), held.cursor.is_none() && held.jobs.is_empty())
            }
            None => (Some(crate::mock::projects()), false),
        };
        let cards = needing(list.records(), projects.as_ref(), self.selected.as_deref(), self.lone.as_deref());
        if cards != self.cards || reading != self.reading {
            self.cards = cards;
            self.reading = reading;
            cx.notify();
        }
    }

    /// The name of the window's project, where it is on one Fleet lists.
    fn selected_name(&self, cx: &gpui::App) -> Option<String> {
        let projects = match self.list.read(cx).fleet() {
            Some(fleet) => fleet.read(cx).held().projects.clone(),
            None => Some(crate::mock::projects()),
        };
        let id = self.selected.as_deref()?;
        projects.as_ref().and_then(|all| all.projects.iter().find(|one| one.id == id)).map(|one| one.name.clone())
    }

    fn open(&mut self, id: &str, cx: &mut Context<Self>) {
        self.list.update(cx, |list, cx| {
            list.open_job(id, cx);
        });
    }

    // -- drawn ---------------------------------------------------------------------------------

    /// Grey shapes where the cards will be, while Fleet has not said which Jobs there are.
    fn bones(&self, look: &Look) -> AnyElement {
        let card = |n: usize| {
            div()
                .id(SharedString::from(format!("needs-bone-{n}")))
                .flex_grow(1.)
                .flex_shrink(1.)
                .flex_basis(look.length(token::SPACE_12) * 5.)
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::BG_OVERLAY))
                .child(bone(look, look.length(token::SPACE_12) * 2.0, look.length(token::SPACE_3)))
                .child(bone(look, look.length(token::SPACE_12) * 3.0, look.length(token::SPACE_3)))
        };
        labelled(div().id("needs-loading").flex().flex_wrap().gap(look.length(token::SPACE_2)).child(card(0)).child(card(1)), Role::Image, "Loading").into_any_element()
    }

    fn empty(&self, look: &Look, cx: &gpui::App) -> AnyElement {
        let said = match self.selected_name(cx) {
            Some(name) => format!("Nothing needs you in {name}"),
            None => "Nothing needs you".to_string(),
        };
        labelled(
            div()
                .id("needs-empty")
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .child(glyph("circle-check", look.length(token::SPACE_4), look.color(token::FG_SUBTLE)))
                .child(SharedString::from(said.clone())),
            Role::Status,
            said,
        )
        .into_any_element()
    }

    /// A Job as one line: its mark, its title, the first thing it waits for and its age.
    fn line(&self, card: &NeedCard, now: DateTime<Utc>, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let ring = ring_colour(look);
        let id = card.id.clone();
        let age = card.since.as_deref().and_then(|at| age(at, now));
        let element = div()
            .id(SharedString::from(format!("needs-line-{}", card.id)))
            .w_full()
            .min_w_0()
            .h(look.length(token::H_ROW_ACTION))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_SM))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(gpui::transparent_black())
            .text_size(look.length(token::TEXT_XS))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |style| style.border_color(ring))
            .on_click(cx.listener(move |this, _, _, cx| this.open(&id, cx)))
            .child(glyph("bell-ring", look.length(token::SPACE_4), look.color(token::YOU)))
            .child(div().flex_none().max_w(look.length(token::SPACE_12) * 4.).truncate().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(card.title.clone())))
            .child(div().flex_1().min_w_0().truncate().text_color(look.color(token::FG_MUTED)).child(SharedString::from(card.lines.first().cloned().unwrap_or_default())))
            .children(age.map(|age| div().flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(age))));
        labelled(element, Role::Button, card.name()).into_any_element()
    }

    /// The Dashboard's card: a title with its mark and its age, and what the Job waits for under them.
    fn card(&self, card: &NeedCard, now: DateTime<Utc>, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let ring = ring_colour(look);
        let hue: Token = token::YOU;
        let id = card.id.clone();
        let age = card.since.as_deref().and_then(|at| age(at, now));
        let mark = labelled(
            div()
                .id(SharedString::from(format!("needs-card-{}-mark", card.id)))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::SPACE_6))
                .tooltip(tip("Needs you"))
                .child(glyph("bell-ring", look.length(token::SPACE_4), look.color(hue))),
            Role::Image,
            "Needs you",
        );
        let lines = card.lines.iter().map(|line| div().line_clamp(2).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(line.clone())));
        let more = card.more.then(|| div().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child("More waiting in the Job"));
        let element = div()
            .id(SharedString::from(format!("needs-card-{}", card.id)))
            .flex_grow(1.)
            .flex_shrink(1.)
            .flex_basis(look.length(token::SPACE_12) * 5.)
            .max_w_full()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .p(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_OVERLAY))
            .text_size(look.length(token::TEXT_XS))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .focusable()
            .tab_stop(true)
            .focus_visible(move |style| style.border_color(ring))
            .on_click(cx.listener(move |this, _, _, cx| this.open(&id, cx)))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(mark)
                    .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(card.title.clone())))
                    .children(age.map(|age| div().flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(age)))),
            )
            .children(lines)
            .children(more);
        labelled(element, Role::Button, card.name()).into_any_element()
    }
}

impl Render for NeedsCards {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let look = &look;
        let now = Utc::now();
        let body = if self.reading {
            self.bones(look)
        } else if self.cards.is_empty() {
            self.empty(look, cx)
        } else if self.view == View::List {
            let lines: Vec<AnyElement> = self.cards.clone().iter().map(|card| self.line(card, now, look, cx)).collect();
            labelled(div().id("needs-cards-list").flex().flex_col().children(lines), Role::List, "Jobs that need you").into_any_element()
        } else {
            let cards: Vec<AnyElement> = self.cards.clone().iter().map(|card| self.card(card, now, look, cx)).collect();
            labelled(div().id("needs-cards-list").flex().flex_wrap().gap(look.length(token::SPACE_2)).children(cards), Role::List, "Jobs that need you").into_any_element()
        };
        div()
            .id("home-needs-cards")
            .size_full()
            .flex()
            .flex_col()
            .font_family(sans(look))
            .text_color(look.color(token::FG_DEFAULT))
            .child(div().id("needs-body").flex_1().min_h_0().overflow_y_scroll().px(look.length(token::SPACE_2)).py(look.length(token::SPACE_2)).child(body))
    }
}
