//! Now, alone in its pane: only what runs at this moment (his ruling of 12 Nov, a departure from
//! Armada Classic's `StoryColumn`, whose bare Now also lists what is owed him, walks, a plan he has
//! not approved and Ahead). Its band holds Ask for an update and Plan, with no lamp: the tab already
//! names the zone, and a dot alone said nothing. Under it stand the agent's row, the acts before it
//! and the subagents at work, then the live page, Fleet at work, the route step under way and the
//! running Checks, the Jobs it started that still run, and Watching while a watch is live. A Job with
//! nothing running draws nothing.
//!
//! The live page the Job serves is a row of its own with Open, which draws it in a tab of its panes.

use chrono::{DateTime, Local};
use gpui::{div, prelude::*, Animation, AnimationExt, AnyElement, Context, FontWeight, Role, SharedString};
use ipc::{AttachmentState, FleetActState, JobState, PlanTaskState, SessionCheckState, SessionRecord, SessionRow};

use super::acts::{button, Tone};
use super::head::{act_button, icon_button};
use super::issues::job_card;
use super::plan::task_look;
use super::pulls::{pull_of, PullChecks, PullState};
use super::rows::{glyph, mono, tip, Size};
use super::side::{Stands, ASK_FOR_UPDATE};
use super::JobView;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// A step of the delivery route (`routeOf`), as its task mark reads it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) struct Step {
    pub label: &'static str,
    pub state: PlanTaskState,
}

/// The route a pull request takes to `main`, and where each step stands now. A step is to come
/// until what it waits on arrives: a pull request, its Checks, the queue, the merge.
pub(super) fn route_of(record: &SessionRecord) -> Vec<Step> {
    let pulls: Vec<_> = record.attachments.iter().filter_map(|one| pull_of(record, one, None)).collect();
    let built: Vec<_> = pulls.iter().filter(|pull| pull.state != PullState::Draft).collect();
    let merged = !pulls.is_empty() && pulls.iter().all(|pull| pull.state == PullState::Merged);
    let open: Vec<_> = built.iter().filter(|pull| pull.state != PullState::Merged).collect();
    let pull = if pulls.is_empty() {
        PlanTaskState::Open
    } else if built.is_empty() {
        PlanTaskState::Working
    } else {
        PlanTaskState::Done
    };
    let ci = if merged {
        PlanTaskState::Done
    } else if built.is_empty() {
        PlanTaskState::Open
    } else if built.iter().any(|pull| pull.checks == PullChecks::Failed) {
        PlanTaskState::Failed
    } else if built.iter().any(|pull| pull.checks == PullChecks::Running) {
        PlanTaskState::Working
    } else {
        PlanTaskState::Done
    };
    let queue = if merged {
        PlanTaskState::Done
    } else if open.iter().any(|pull| pull.queued || pull.auto) {
        PlanTaskState::Working
    } else {
        PlanTaskState::Open
    };
    let main = if merged { PlanTaskState::Done } else { PlanTaskState::Open };
    [("Pull request", pull), ("ci", ci), ("Merge queue", queue), ("main", main)].into_iter().map(|(label, state)| Step { label, state }).collect()
}

impl JobView {
    /// A Mod Job's route (`routeOf`, kind `mod`): the mod made, its last Check, and one of its mods on.
    pub(super) fn mod_route(&self, job: &SessionRecord, cx: &gpui::App) -> Vec<Step> {
        let made = self.mods_made(job.id.as_str(), cx);
        let check = match self.check_rows(job.id.as_str(), cx).first() {
            Some(SessionRow::Check { state: ipc::SessionCheckState::Running, .. }) => PlanTaskState::Working,
            Some(SessionRow::Check { state: ipc::SessionCheckState::Passed, .. }) => PlanTaskState::Done,
            Some(SessionRow::Check { .. }) => PlanTaskState::Failed,
            _ => PlanTaskState::Open,
        };
        let done = |yes: bool| if yes { PlanTaskState::Done } else { PlanTaskState::Open };
        [("Mod", done(!made.is_empty())), ("Check", check), ("On", done(made.iter().any(|one| one.enabled)))].into_iter().map(|(label, state)| Step { label, state }).collect()
    }

    /// The route the Job's landing takes (`routeOf`, kind `landingOf`): a Mod Job's, the findings of a
    /// spike, a document or report and its reading, else a pull request's. A page waiting on his answer
    /// is still being written.
    pub(super) fn route(&self, job: &SessionRecord, cx: &gpui::App) -> Vec<Step> {
        if job.r#mod {
            return self.mod_route(job, cx);
        }
        let lands = self.work(job, cx).lands;
        let forms: &[&str] = if lands == Some(ipc::Lands::Report) { &["doc", "document", "file"] } else { &["doc", "document"] };
        let artifacts = || job.attachments.iter().filter(|one| one.kind == "artifact");
        let form = |one: &ipc::Attachment| one.detail.get("form").cloned().unwrap_or_default();
        let made = artifacts().any(|one| forms.contains(&form(one).as_str()));
        let waits = artifacts().filter(|one| form(one) == "document").any(|one| {
            let page = one.detail.get("page").cloned().unwrap_or_else(|| one.target.clone());
            job.waiting_for.iter().any(|item| item.source == ipc::WaitingSource::Document && item.id.strip_prefix("document:") == Some(page.as_str()))
        });
        let doc = if !made { PlanTaskState::Open } else if waits { PlanTaskState::Working } else { PlanTaskState::Done };
        let labels: &[&'static str] = match lands {
            Some(ipc::Lands::Spike) => &["Findings"],
            Some(ipc::Lands::Document | ipc::Lands::Report) => &["Document", "Read"],
            _ => return route_of(job),
        };
        labels.iter().enumerate().map(|(at, label)| Step { label, state: if at == 0 { doc } else { PlanTaskState::Open } }).collect()
    }
}

/// A step Armada names after something it reports is drawn as a reading (`SYSTEM`).
fn system(label: &str) -> bool {
    matches!(label, "ci" | "main")
}

/// Whole minutes since an instant, to the unit above an hour: `<1m`, `12m`, `1h 04m` (`spanSince`).
pub(super) fn span_since(since: &str, now: DateTime<Local>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(since).ok()?;
    let minutes = (now.with_timezone(&chrono::Utc) - then.with_timezone(&chrono::Utc)).num_minutes().max(0);
    Some(match minutes {
        0 => "<1m".to_string(),
        1..=59 => format!("{minutes}m"),
        _ => format!("{}h {:02}m", minutes / 60, minutes % 60),
    })
}

/// The line a run of tool calls that ends the thread reads as, while the turn runs (`detectedOf`).
pub(super) fn detected_of(rows: &[SessionRow], working: bool) -> Option<String> {
    if !working {
        return None;
    }
    let mut run: Vec<&str> = Vec::new();
    for row in rows.iter().rev() {
        match row {
            SessionRow::Tool { text, .. } => run.insert(0, text.as_str()),
            SessionRow::Message { .. } => break,
            _ if !run.is_empty() => break,
            _ => {}
        }
    }
    let line = if run.is_empty() { String::new() } else { super::calls::calls_line(&run, true) };
    (!line.is_empty()).then_some(line)
}

/// A glyph that names itself on hover, in the row's lead column (`Lead`).
pub(super) fn lead(look: &Look, key: &str, icon: &'static str, ink: Token, said: &str, pulse: bool) -> AnyElement {
    let mark = glyph(look, icon, Size::Small, look.color(ink));
    let mark = if pulse {
        mark.with_animation(
            SharedString::from(format!("now-pulse:{key}")),
            Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.35, 1.)),
            |mark, at| mark.opacity(at),
        )
        .into_any_element()
    } else {
        mark.into_any_element()
    };
    labelled(
        div().id(SharedString::from(format!("now-lead:{key}"))).flex_none().w(look.length(token::SPACE_4)).flex().justify_center().tooltip(tip(said.to_string())).child(mark),
        Role::Image,
        said.to_string(),
    )
    .into_any_element()
}

/// A row's words: quiet unless the row is at work or calls him, a reading where the system named it.
pub(super) fn words(look: &Look, text: impl Into<SharedString>, ink: Token, strong: bool, reading: bool, wraps: bool) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .text_color(look.color(ink))
        .when(strong, |words| words.font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))))
        .when(reading, |words| words.font_family(mono(look)))
        .when(wraps, |words| words.line_clamp(2).text_ellipsis())
        .when(!wraps, |words| words.truncate())
        .child(text.into())
}

/// How long a call or an act has run, in the row's last column (`Since`).
pub(super) fn since(look: &Look, key: &str, at: &str, said: &str) -> Option<AnyElement> {
    let span = span_since(at, Local::now())?;
    Some(
        labelled(
            div().id(SharedString::from(format!("now-since:{key}"))).flex_none().text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).tooltip(tip(said.to_string())).child(SharedString::from(span.clone())),
            Role::Image,
            format!("{said}: {span}"),
        )
        .into_any_element(),
    )
}

/// A row named to the accessibility tree, which needs an id to carry its label.
pub(super) fn named(key: &str, row: gpui::Div) -> gpui::Stateful<gpui::Div> {
    row.id(SharedString::from(format!("now-beat:{key}")))
}

/// One row (`.sv-beat`): the lead, the words, what stands last, and under them what the turn is doing.
pub(super) fn beat(look: &Look, lead: AnyElement, words: impl IntoElement, last: Option<AnyElement>, line: Option<(SharedString, Token)>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .text_size(look.length(token::TEXT_XS))
        .line_height(look.length(token::LEADING_XS))
        .text_color(look.color(token::FG_MUTED))
        .child(div().flex().items_center().gap(look.length(token::SPACE_2)).min_h(look.length(token::H_ROW)).child(lead).child(words).children(last))
        .children(line.map(|(line, ink)| {
            div()
                .pl(look.length(token::SPACE_4) + look.length(token::SPACE_2))
                .pb(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_2XS))
                .line_height(look.length(token::LEADING_2XS))
                .text_color(look.color(ink))
                .child(line)
        }))
}

/// A step's task mark: its glyph, hue and word, pulsing while it works (`Mark`).
fn step_lead(look: &Look, key: &str, state: PlanTaskState) -> AnyElement {
    let (icon, ink, said) = task_look(state);
    lead(look, key, icon, ink, said, state == PlanTaskState::Working)
}

/// A step of the route under way or to come (`RouteBeat`).
fn route_beat(look: &Look, step: Step) -> AnyElement {
    let ink = match step.state {
        PlanTaskState::Failed => token::STEP_FAILED,
        PlanTaskState::Open => token::FG_SUBTLE,
        _ => token::FG_DEFAULT,
    };
    let strong = matches!(step.state, PlanTaskState::Working | PlanTaskState::Failed);
    labelled(named(&format!("route:{}", step.label), beat(look, step_lead(look, &format!("route:{}", step.label), step.state), words(look, step.label, ink, strong, system(step.label), false), None, None)), Role::Group, step.label).into_any_element()
}

/// A Job it started outside its plan that has not finished (`finishedChild`): Fleet has not ended it
/// (`session.dead`), and its row does not read done, ended or out of reach. An ended Job may carry no
/// row mark at all, so its own state is read first.
fn running_child(child: &SessionRecord) -> bool {
    child.state != ipc::SessionState::Ended && !matches!(child.mark.map(|mark| mark.state), Some(JobState::Done | JobState::Ended | JobState::Quiet))
}

impl JobView {
    /// Now's acts: Sketch while a plan with a sketch is drafted, Ask for an update, and Plan once the
    /// plan is approved.
    pub(super) fn now_acts(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let job = self.record(id, cx);
        let plan = job.and_then(|job| job.plan.as_ref());
        let sketch = plan.filter(|plan| !plan.approved).and_then(|plan| plan.sketch.as_ref()).and_then(|sketch| self.sketch_card(id, &sketch.id, cx)).map(|card| {
            labelled(
                icon_button(look, "now-sketch", "pencil-ruler", "Sketch".into(), false, false).on_click(cx.listener(move |this, _, window, cx| this.read_sketch(&card, &card, window, cx))),
                Role::Button,
                "Sketch",
            )
        });
        let ask = (!self.closed(id, cx)).then(|| {
            labelled(
                icon_button(look, "side-ask-update", "message-circle-more", "Ask for an update".into(), false, false)
                    .on_click(cx.listener(|this, _, window, cx| this.send_line(ASK_FOR_UPDATE.to_string(), window, cx))),
                Role::Button,
                "Ask for an update",
            )
        });
        // On a Job in panes the whole plan opens as the Job's Plan tab.
        let whole = plan.filter(|plan| plan.approved).map(|_| {
            labelled(act_button(look, "now-plan", "list-tree", "whole", "Plan".into(), false, false).on_click(cx.listener(|this, _, window, cx| this.add_tab("plan", window, cx))), Role::Button, "Plan")
        });
        div().flex().items_center().gap(look.length(token::SPACE_1)).children(sketch).children(ask).children(whole).into_any_element()
    }

    /// Now alone in its pane: the act this second, the five before it and the subagents at work, with Now's acts at the
    /// right of the first row, never on a row of their own. Nothing where there is nothing to say.
    pub(super) fn side_now(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> AnyElement {
        let Some(body) = self.now_parts(id, look, cx) else { return div().into_any_element() };
        div().flex().items_start().gap(look.length(token::SPACE_2)).child(div().flex_1().min_w_0().child(body)).child(self.now_acts(id, look, cx)).into_any_element()
    }

    /// Now's rows, absent with none. Only what runs at this moment (his ruling, 12 Nov): the call or
    /// the quiet since the last act, the five acts before it, the subagents and tasks at work, then the
    /// live page, Fleet at work, a slot wait, the route step under way, the running Checks, the Jobs it
    /// started that still run and Watching while a watch is live. What waits on him, what is finished
    /// and what has not started leave it.
    pub(super) fn now_parts(&self, id: &SharedString, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let job = self.record(id, cx).cloned()?;
        let head = self.thread(id, cx).map(|held| held.head.clone());
        let rows = self.thread_rows(id, cx);
        let working = self.working(id, cx);
        let acts = super::now_acts::last_acts(&rows, head.as_ref().is_some_and(|head| head.open_call.is_some()));
        let stuck = job.mark.is_some_and(|mark| mark.state == JobState::Stuck);
        let editing = job.plan.is_some() && (job.plan.as_ref().is_some_and(|plan| !plan.approved) || !self.plan_marks(id).is_empty());
        let work = self.work(&job, cx);
        let gates = self.by_gates(id, &job);
        let place = super::side::placed(&job);
        let at_work = !editing && job.plan.iter().filter(|plan| plan.approved).flat_map(|plan| plan.groups.iter()).any(|group| place(group) == Stands::Working);

        // The agent's row says what Fleet saw: stuck on the call it has not come back from, the call it
        // is in and for how long, or what it detected. A Job doing nothing draws no row.
        let call = head.as_ref().and_then(|head| head.open_call.clone());
        let detected = detected_of(&rows, working && !self.closed(id, cx));
        let account = job.activity.as_ref().and_then(|activity| activity.account.as_ref()).and_then(|account| account.now.clone()).filter(|_| working && detected.is_none());
        let line_now = account.filter(|_| !at_work).map(|line| (SharedString::from(line), token::STEP_RUNNING));
        let agent = if stuck {
            let quiet = job.last_heard_at.as_ref().and_then(|at| span_since(at.as_str(), Local::now())).map(|span| (SharedString::from(format!("No word for {span}")), token::FG_MUTED));
            let name = call.as_ref().map_or_else(|| "Stuck".to_string(), |call| call.text.clone());
            Some((name.clone(), beat(look, lead(look, "agent", "clock", token::STATUS_AWAITING_REVIEW, "Stuck", false), words(look, name, token::FG_DEFAULT, true, call.is_some(), false), None, quiet)))
        } else if let Some(call) = call.as_ref().filter(|_| working) {
            let (icon, ink, said) = task_look(PlanTaskState::Working);
            Some((call.text.clone(), beat(look, lead(look, "agent", icon, ink, said, false), words(look, call.text.clone(), token::FG_DEFAULT, true, true, false), since(look, "agent", call.since.as_str(), "On this call for"), line_now.clone())))
        } else if detected.is_some() || line_now.is_some() || working {
            let (icon, ink, said) = task_look(if working { PlanTaskState::Working } else { PlanTaskState::Open });
            let strong = detected.is_some();
            let name = detected.clone().unwrap_or_else(|| "Agent".to_string());
            Some((name.clone(), beat(look, lead(look, "agent", icon, ink, said, false), words(look, name, if strong { token::FG_DEFAULT } else { token::FG_MUTED }, strong, false, false), None, line_now.clone())))
        } else {
            None
        };
        // With no act this second, Now says since when the Job has been quiet, or nothing where there is no time to give.
        let act_now = agent.map(|(name, row)| labelled(named("agent", row), Role::Group, name).into_any_element()).or_else(|| self.now_idle(id, &job, &acts, look, cx));
        // The page the Job is building, its dev server or the page it showed last.
        let live = job.activity.as_ref().and_then(|activity| activity.live.clone()).map(|live| self.live_beat(id, &live, job.mac.as_deref(), look, cx));

        // Fleet at work on the Job, one more worker beside the agent.
        let fleet = head.iter().flat_map(|head| head.fleet_acts.iter()).filter(|act| act.state == FleetActState::UnderWay).map(|act| {
            let key = format!("fleet:{}", act.id);
            let said = words(look, act.said.clone(), token::FG_MUTED, false, false, false).id(SharedString::from(format!("now-fleet-said:{}", act.id)));
            let said = match act.why.clone() {
                Some(why) => said.tooltip(tip(why)).into_any_element(),
                None => said.into_any_element(),
            };
            labelled(named(&key, beat(look, lead(look, &key, "server", token::FG_SUBTLE, "Fleet", false), said, since(look, &key, act.at.as_str(), "Under way for"), None)), Role::Group, act.said.clone()).into_any_element()
        });
        // Waiting for a worktree slot: a fact he asked to see in Now too, though nothing runs, and it asks nothing.
        let slot_wait = job.slot_wait.as_ref().map(|wait| {
            let said = crate::slot_wait::said(wait);
            labelled(named("slot-wait", beat(look, lead(look, "slot-wait", "hard-drive", token::FG_SUBTLE, "Waiting", false), words(look, said.clone(), token::FG_MUTED, false, false, true), None, None)), Role::Group, said).into_any_element()
        });
        // A step of the route the workflow already names is that step, not a second row; a plan that
        // ends on gates says where it is on its track instead.
        let route = self.route(&job, cx);
        let under_way = route.iter().filter(|step| !gates && step.state == PlanTaskState::Working && !work.names(step.label)).map(|step| route_beat(look, *step));
        let check_rows = rows.iter().filter_map(|row| match row {
            SessionRow::Check { id, name, state: SessionCheckState::Running, .. } => {
                Some(labelled(named(&format!("check:{id}"), beat(look, step_lead(look, &format!("check:{id}"), PlanTaskState::Working), words(look, name.clone(), token::FG_MUTED, false, true, false), None, None)), Role::Group, name.clone()).into_any_element())
            }
            _ => None,
        });

        let beats: Vec<AnyElement> = live.into_iter().chain(fleet).chain(slot_wait).chain(under_way).chain(check_rows).collect();
        let beats = (!beats.is_empty()).then(|| labelled(div().id("now-beats").flex().flex_col().gap(look.length(token::SPACE_1)).children(beats), Role::List, "Now").into_any_element());
        // Watching stands at the foot only while a watch is live.
        let watching = self.watches_of(id, cx).iter().any(|watch| watch.live).then(|| self.watching(&job, look, cx)).flatten();
        let rows: Vec<AnyElement> = act_now
            .into_iter()
            .chain(self.now_last_acts(&acts, look))
            .chain(self.now_running(id, look, cx).or_else(|| self.now_subagents(&job, look)))
            .chain(beats)
            .chain(self.now_children(&job, look, cx))
            .chain(watching)
            .collect();
        (!rows.is_empty()).then(|| div().flex().flex_col().gap(look.length(token::SPACE_2)).children(rows).into_any_element())
    }

}

impl JobView {
    /// The Job's live page (`SessionLive`): its name, and under it its address or what Open came to; at its end the
    /// chip of the Mac that serves it where that is another, and Open, which draws it in a tab.
    fn live_beat(&self, id: &SharedString, live: &ipc::SessionLive, mac: Option<&str>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = format!("live:{}", live.url);
        let opening = self.page_open(id, &live.url) == Some(&super::web_pages::PageOpen::Opening);
        let line = match self.page_words(id, &live.url) {
            Some(said) => (SharedString::from(said), token::FG_MUTED),
            None => (SharedString::from(live.url.clone()), token::FG_SUBTLE),
        };
        let held = live.clone();
        let open = icon_button(look, "now-live-open", "external-link", "Open the page in a tab".into(), false, opening);
        let open = labelled(if opening { open } else { open.on_click(cx.listener(move |this, _, window, cx| this.press_live(&held, window, cx))) }, Role::Button, format!("Open {}", live.title));
        let chip = mac.and_then(|mac| crate::pairing::chip(Some(mac), cx)).map(|chip| crate::pairing::pill(look, SharedString::from(format!("live-mac:{}", live.url)), &chip));
        let end = div().flex().flex_none().items_center().gap(look.length(token::SPACE_2)).children(chip).child(open).into_any_element();
        let row = beat(look, lead(look, &key, "app-window", token::ACCENT, "Live page", false), words(look, live.title.clone(), token::FG_DEFAULT, true, false, false), Some(end), Some(line));
        labelled(named(&key, row), Role::Group, live.title.clone()).into_any_element()
    }

    /// The subagents at work on a Job with no plan (`SubagentsAtWork`): each its task and its type.
    fn now_subagents(&self, job: &SessionRecord, look: &Look) -> Option<AnyElement> {
        if job.plan.is_some() {
            return None;
        }
        let rows: Vec<_> = job
            .attachments
            .iter()
            .filter(|one| one.kind == "subagent" && one.state == AttachmentState::Standing)
            .map(|one| {
                let subagent = super::ledger::subagent_of(one);
                let kind = subagent.agent_type.clone().map(|kind| div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE)).child(kind));
                labelled(named(&format!("subagent:{}", one.target), beat(look, step_lead(look, &format!("subagent:{}", one.target), PlanTaskState::Working), words(look, subagent.task.clone(), token::FG_DEFAULT, false, false, false), kind.map(IntoElement::into_any_element), None)), Role::Group, subagent.task).into_any_element()
            })
            .collect();
        (!rows.is_empty()).then(|| labelled(div().id("now-subagents").flex().flex_col().children(rows), Role::List, "Subagents").into_any_element())
    }

    /// The Jobs it started outside its plan that still run, each its card.
    fn now_children(&self, job: &SessionRecord, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let cards: Vec<_> = job
            .attachments
            .iter()
            .filter(|one| one.kind == "started_to" && !one.detail.contains_key("group"))
            .filter_map(|one| self.record(&one.target, cx))
            .filter(|child| running_child(child))
            .map(|child| job_card(child, look, cx))
            .collect();
        (!cards.is_empty()).then(|| labelled(div().id("now-jobs").flex().flex_col().gap(look.length(token::SPACE_2)).pt(look.length(token::SPACE_2)).children(cards), Role::List, "Jobs").into_any_element())
    }

    /// A plan he has not approved, or one he marked, edited in place with its answers: on the Plan tab, as the
    /// Spine's Now drew it.
    pub(super) fn now_plan(&self, id: &SharedString, job: &SessionRecord, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let marks = self.plan_marks(id);
        let plan = job.plan.clone().filter(|plan| !plan.approved || !marks.is_empty()).filter(|_| !self.review_open())?;
        let send = labelled(
            button(look, "side-plan-send", "Send changes", Tone::Secondary, false, None, !marks.is_empty())
                .when(!marks.is_empty(), |send| send.on_click(cx.listener(|this, _, window, cx| this.side_plan(false, window, cx)))),
            Role::Button,
            "Send the plan's changes",
        );
        let approve = labelled(
            button(look, "side-plan-approve", "Approve", Tone::Primary, false, None, true)
                .tooltip(tip(if marks.is_empty() { "Approve the plan" } else { "Approve with these changes" }))
                .on_click(cx.listener(|this, _, window, cx| this.side_plan(true, window, cx))),
            Role::Button,
            "Approve the plan",
        );
        Some(
            div()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .pt(look.length(token::SPACE_3))
                .child(self.plan_editor(id, &plan, None, true, look, cx))
                .child(div().flex().justify_end().gap(look.length(token::SPACE_2)).child(send).child(approve))
                .into_any_element(),
        )
    }

    /// Approve or Send changes from the plan's editor, with what he marked.
    fn side_plan(&mut self, approve: bool, window: &mut gpui::Window, cx: &mut Context<Self>) {
        let Some((job, plan)) = self.plan_of_shown(cx) else { return };
        let marks = self.take_marks(&job);
        let session_id = ipc::SessionId::carried(job.to_string());
        let (route, body) = if approve && marks.is_empty() {
            ("/sessions/plan/approve", ipc::encode(&ipc::ApprovePlan { session_id, version: plan.version }))
        } else {
            ("/sessions/plan/changes", ipc::encode(&ipc::SendPlanChanges { session_id, version: plan.version, marks, approve }))
        };
        self.post_with(job, route, body.map_err(|why| format!("{why:?}")), |_, _, _| {}, window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_started_job_fleet_ended_is_not_running_with_or_without_a_row_mark() {
        let jobs = crate::mock::jobs("job-now").expect("the fixture decodes");
        let of = |id: &str| jobs.iter().find(|job| job.id.as_str() == id).expect("in the fixture");
        assert!(running_child(of("mock-09")));
        for ended in ["mock-15", "mock-16", "mock-17"] {
            assert!(!running_child(of(ended)), "{ended} has ended");
        }
        assert!(!running_child(of("mock-12")), "out of reach");
    }

    const IDLE_JOB: &str = "plan-tab-2";

    /// Whether Now has any row to draw for the Job.
    fn now_has_rows(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> bool {
        view.update_in(cx, |view, _, cx| {
            let look = cx.global::<Look>();
            view.now_parts(&IDLE_JOB.into(), look, cx).is_some()
        })
    }

    /// The Spine's Now listed what waited on him too. That is not Now's: with nothing running it draws nothing, an owed item or no.
    #[gpui::test]
    fn now_draws_nothing_for_a_job_with_nothing_running_whatever_waits_on_him(cx: &mut gpui::TestAppContext) {
        let item = r#"{"id":"restart","text":"Restart Fleet","since":"2026-11-30T10:00:00Z","source":"agent","steps":["Quit Bridge","Run `scripts/restart`"]}"#;
        let (view, cx) = crate::job_view::parts_fold::rooted_job(cx, "plan-tab", IDLE_JOB, gpui::size(gpui::px(1440.), gpui::px(900.)), |jobs| {
            let job = jobs.iter_mut().find(|one| one.id.as_str() == IDLE_JOB).expect("the fixture has it");
            job.waiting_for = vec![ipc::decode::<ipc::WaitingItem>("item", item.as_bytes()).expect("an item decodes")];
        });
        assert!(!now_has_rows(&view, cx), "an owed item, a skipped step and a step to come draw nothing in Now");
    }

    /// The control for the test above: the same Job with something that runs for it draws a row, so the nothing is Now's own.
    #[gpui::test]
    fn now_draws_a_row_for_the_same_job_once_it_waits_for_a_slot(cx: &mut gpui::TestAppContext) {
        let (view, cx) = crate::job_view::parts_fold::rooted_job(cx, "plan-tab", IDLE_JOB, gpui::size(gpui::px(1440.), gpui::px(900.)), |jobs| {
            let job = jobs.iter_mut().find(|one| one.id.as_str() == IDLE_JOB).expect("the fixture has it");
            job.slot_wait = Some(ipc::SlotWait { since: ipc::Instant::carried("2026-11-30T10:00:00.000Z"), ahead: 1, holders: Vec::new(), creating_since: None, create_refused: None });
        });
        assert!(now_has_rows(&view, cx), "a Job waiting for a slot has its row");
    }
}
