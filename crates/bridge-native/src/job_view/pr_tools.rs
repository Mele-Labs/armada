//! The pull request panel's Review tab runs review tools by hand. A rail at the left ticks the tools, runs the
//! ticked ones or one alone, and stops one going; the right side reads every tool's findings, worst first, each
//! with the code around its line. Fleet lists the tools (`GET /review_tools`), starts a run (`POST /review_runs`),
//! stops one (`POST /review_stops`) and says each change of state as `review_run.changed`. A run lives in Fleet,
//! so closing the panel stops nothing, and the panel reads the runs again when it opens.

use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{div, prelude::*, Animation, AnimationExt, AnyElement, App, Context, FontWeight, Hsla, Role, SharedString, Task, Toggled, Window};
use ipc::{PullRequestFilePatches, ReviewFinding, ReviewResult, ReviewRun, ReviewRunKind, ReviewRunState, ReviewRuns, ReviewSeverity, ReviewTools, StartReviewRun, StopReviewRun};

use super::pr_panel::{icon_button, small_button, PullPanel, PullTab};
use super::pulls::state_chip;
use super::rows::{glyph, mono, tip, Size};
use super::tune::{agent_trigger, InstallAsked, TunePicker, Tuned};
use super::wire::encoded;
use super::JobView;
use crate::diff;
use crate::labels::labelled;
use crate::look::{token, Look, Token};
use crate::reviews::shared;

/// A review tool he can tick.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Pick {
    pub id: String,
    pub name: String,
    /// As a sentence says it after another: `possible bugs`.
    pub said: String,
    /// Ticked until he ticks for himself.
    pub first: bool,
}

/// The tab's tools and the runs on this pull request.
#[derive(Default)]
pub(super) struct Tools {
    /// The repository's tools as Fleet listed them, or why it did not.
    pub picks: Option<Result<Vec<Pick>, String>>,
    /// Every run kept or going for this pull request.
    pub runs: Option<Vec<ReviewRun>>,
    /// Why the runs could not be read.
    pub runs_said: Option<String>,
    asked_picks: bool,
    asked_runs: bool,
    /// The tools whose Run or Stop Fleet has not answered yet.
    pub pressing: BTreeSet<String>,
    /// Fleet's reason for a refused run or stop.
    pub said: Option<String>,
    /// The tool whose findings alone are shown, pressed on its row.
    pub only: Option<String>,
    /// The agent and model the runs are asked on from here, none for the project's choice.
    pub harness: Option<String>,
    pub model: Option<String>,
    /// The agent menu, or the install sheet it opened, over the panel.
    pub tuner: Option<(gpui::AnyView, Vec<gpui::Subscription>)>,
    /// The second hand that redraws a going run's time, while one goes.
    ticking: Rc<Cell<bool>>,
    _tick: Option<Task<()>>,
}

impl Tools {
    fn listed(&self) -> &[Pick] {
        self.picks.as_ref().and_then(|picks| picks.as_ref().ok()).map_or(&[], Vec::as_slice)
    }

    fn pick_of(&self, id: &str) -> Option<&Pick> {
        self.listed().iter().find(|one| one.id == id)
    }

    /// A run of this pull request is queued or running.
    pub(super) fn going(&self) -> bool {
        self.runs.as_deref().is_some_and(|runs| runs.iter().any(|run| run.kind == ReviewRunKind::Tool && going(run.state)))
    }
}

/// What is kept across panels: his ticks by repository, and the mock Fleet's runs, which go on with no panel open.
#[derive(Default)]
struct Kept {
    ticks: HashMap<String, BTreeSet<String>>,
    mock: HashMap<String, Vec<ReviewRun>>,
    epoch: Option<Instant>,
}

impl gpui::Global for Kept {}

fn going(state: ReviewRunState) -> bool {
    matches!(state, ReviewRunState::Queued | ReviewRunState::Running)
}

/// The tools ticked for a repository: his own once he ticked one, else the ones its tools run first.
fn ticked(manifest: &str, picks: &[Pick], cx: &App) -> BTreeSet<String> {
    match cx.try_global::<Kept>().and_then(|kept| kept.ticks.get(manifest)) {
        Some(ticks) => ticks.clone(),
        None => picks.iter().filter(|one| one.first).map(|one| one.id.clone()).collect(),
    }
}

/// Where a tool stands on the rail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Stand {
    NotRun,
    Queued,
    Running,
    /// Done, with this many findings.
    Found(usize),
    Clear,
    Failed(String),
    Stopped,
    /// Its newest run read an older commit, this one, with what it found there.
    Older(String, Option<usize>),
}

/// The newest run of each tool at any head, by its name.
pub(super) fn latest_runs(runs: &[ReviewRun]) -> HashMap<&str, &ReviewRun> {
    let mut latest: HashMap<&str, &ReviewRun> = HashMap::new();
    for run in runs.iter().filter(|run| run.kind == ReviewRunKind::Tool && run.since.is_none()) {
        let newer = latest.get(run.name.as_str()).is_none_or(|held| held.started_at < run.started_at);
        if newer {
            latest.insert(run.name.as_str(), run);
        }
    }
    latest
}

/// One finding as Files draws it: its run's tool id, the tool's name, its place in the run, and the finding.
pub(super) struct FileFinding<'a> {
    pub run: &'a str,
    pub tool: String,
    pub at: usize,
    pub finding: &'a ReviewFinding,
}

/// The findings on `path` from each tool's newest finished run at the page's head, worst first. A run that read an
/// older head is left out of Files, since its line numbers may name other lines now.
pub(super) fn file_findings<'a>(panel: &'a PullPanel, path: &str) -> Vec<FileFinding<'a>> {
    let tools = &panel.tools;
    let head = panel.page().and_then(|page| page.head.as_deref());
    let mut found: Vec<FileFinding<'a>> = tools
        .runs
        .as_deref()
        .map(latest_runs)
        .unwrap_or_default()
        .into_values()
        .filter(|run| run.state == ReviewRunState::Done && head.is_none_or(|head| head == run.head))
        .flat_map(|run| {
            let tool = tools.pick_of(&run.name).map_or_else(|| run.name.clone(), |one| one.name.clone());
            findings_of(run).unwrap_or_default().iter().enumerate().filter(|(_, finding)| finding.at.path == path).map(move |(at, finding)| FileFinding { run: run.name.as_str(), tool: tool.clone(), at, finding })
        })
        .collect();
    found.sort_by_key(|one| (severity_rank(one.finding.severity), one.run, one.at));
    found
}

/// A finding as a card in Files, under its lines: the diff shows the code, so the card holds its head and words.
pub(super) fn file_finding_card(one: &FileFinding, look: &Look, cx: &Context<JobView>) -> AnyElement {
    finding_card(one.run, &one.tool, one.at, one.finding, None, false, look, cx)
}

fn findings_of(run: &ReviewRun) -> Option<&[ReviewFinding]> {
    match &run.result {
        Some(ReviewResult::Findings { findings }) => Some(findings),
        _ => None,
    }
}

/// A tool's place on the rail, from its newest run and the head the page is at.
pub(super) fn stand_of(run: Option<&ReviewRun>, head: Option<&str>) -> Stand {
    let Some(run) = run else { return Stand::NotRun };
    if going(run.state) {
        return if run.state == ReviewRunState::Queued { Stand::Queued } else { Stand::Running };
    }
    if head.is_some_and(|head| head != run.head) {
        return Stand::Older(run.head.clone(), findings_of(run).map(<[ReviewFinding]>::len));
    }
    match run.state {
        ReviewRunState::Done => match findings_of(run) {
            Some(findings) if !findings.is_empty() => Stand::Found(findings.len()),
            Some(_) => Stand::Clear,
            None => Stand::Failed("The run ended without findings".into()),
        },
        ReviewRunState::Failed => Stand::Failed(run.failed.clone().unwrap_or_else(|| "The run ended without an answer".into())),
        ReviewRunState::Stopped => Stand::Stopped,
        ReviewRunState::Queued | ReviewRunState::Running => Stand::Running,
    }
}

/// A stand's registry glyph, its hue, the word VoiceOver adds to the tool's name, and its tooltip.
fn stand_look(stand: &Stand) -> (&'static str, Token, &'static str, String) {
    match stand {
        Stand::NotRun => ("circle", token::FG_SUBTLE, "not run", "Not run on this commit".into()),
        Stand::Queued => ("loader-circle", token::STATUS_RUNNING, "queued", "Waiting for a place to read the pull request in".into()),
        Stand::Running => ("loader-circle", token::STATUS_RUNNING, "running", "Reading the pull request".into()),
        Stand::Found(_) => ("circle-alert", token::RUN_FAILED, "found something", "Found something on this commit".into()),
        Stand::Clear => ("circle-check", token::RUN_PASSED, "found nothing", "Found nothing on this commit".into()),
        Stand::Failed(why) => ("circle-x", token::RUN_FAILED, "failed", why.clone()),
        Stand::Stopped => ("circle", token::FG_SUBTLE, "stopped", "Stopped before it finished".into()),
        Stand::Older(head, _) => ("clock", token::STATUS_AWAITING_REVIEW, "from an older commit", format!("Read {}, an older commit", short(head))),
    }
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// A finding's severity as a chip: red for high, amber for medium, blue for low, as the Reviews screen hues its flags.
fn severity_look(severity: ReviewSeverity) -> (&'static str, &'static str, Token, &'static str) {
    match severity {
        ReviewSeverity::High => ("circle-x", "High", token::RUN_FAILED, "A high severity finding"),
        ReviewSeverity::Medium => ("triangle-alert", "Medium", token::STATUS_AWAITING_REVIEW, "A medium severity finding"),
        ReviewSeverity::Low => ("info", "Low", token::ACCENT, "A low severity finding"),
    }
}

fn severity_rank(severity: ReviewSeverity) -> u8 {
    match severity {
        ReviewSeverity::High => 0,
        ReviewSeverity::Medium => 1,
        ReviewSeverity::Low => 2,
    }
}

/// A going run's time, as `0:42`.
fn clock_of(started_at: &str, now: chrono::DateTime<chrono::Utc>) -> Option<String> {
    let started = chrono::DateTime::parse_from_rfc3339(started_at).ok()?;
    let seconds = (now - started.with_timezone(&chrono::Utc)).num_seconds().max(0);
    Some(format!("{}:{:02}", seconds / 60, seconds % 60))
}

/// One line of the code around a finding, on the head's side.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Line {
    pub number: u64,
    pub text: String,
    pub added: bool,
    /// One of the finding's own lines.
    pub own: bool,
}

/// The finding's own lines and two either side, from the patch of `path`. None where its first line is not in the patch.
pub(super) fn lines_around(patches: &PullRequestFilePatches, path: &str, start: u64, end: u64) -> Option<Vec<Line>> {
    let file = patches.files.iter().find(|file| file.path == path)?;
    let drawn = diff::file_diff_of(path, file.patch.as_deref(), file.said.as_deref());
    let lines = &drawn.files.first()?.lines;
    // A long range keeps its first lines, so a card stays a card.
    let end = end.clamp(start, start + 4);
    let numbered: Vec<(u64, &diff::DiffLine)> = diff::places(lines)
        .into_iter()
        .zip(lines)
        .filter_map(|(place, line)| place.filter(|(_, old)| !old).map(|(number, _)| (number, line)))
        .collect();
    if !numbered.iter().any(|(number, _)| *number == start) {
        return None;
    }
    Some(
        numbered
            .into_iter()
            .filter(|(number, _)| (start.saturating_sub(2)..=end + 2).contains(number))
            .map(|(number, line)| Line {
                number,
                text: line.text.get(1..).unwrap_or_default().to_string(),
                added: line.kind == diff::LineKind::Added,
                own: (start..=end).contains(&number),
            })
            .collect(),
    )
}

/// Where a finding points, as `path:line` or `path:start-end`.
fn place_of(finding: &ReviewFinding) -> String {
    if finding.at.end > finding.at.start {
        format!("{}:{}-{}", finding.at.path, finding.at.start, finding.at.end)
    } else {
        format!("{}:{}", finding.at.path, finding.at.start)
    }
}

/// The mock Fleet's clock: a fixed morning, moved on by the app's own clock, so a walk's pictures say the same times.
fn mock_now(cx: &App) -> chrono::DateTime<chrono::Utc> {
    let base = chrono::DateTime::parse_from_rfc3339("2026-12-04T10:00:00Z").map(|at| at.with_timezone(&chrono::Utc)).unwrap_or_default();
    let gone = cx.try_global::<Kept>().and_then(|kept| kept.epoch).map_or(Duration::ZERO, |epoch| cx.background_executor().now().saturating_duration_since(epoch));
    base + chrono::Duration::from_std(gone).unwrap_or_default()
}

impl JobView {
    /// The repository's tools once the Review tab is in front, and this pull request's runs on any tab, so the tab can
    /// say a run is going.
    pub(super) fn want_pull_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(manifest), number) = (panel.pull.manifest.clone(), panel.pull.number) else { return };
        let review = panel.tab == PullTab::Review;
        let (want_picks, want_runs) = (review && !panel.tools.asked_picks, !panel.tools.asked_runs);
        // The code around a finding comes from the pull request's patches.
        if review && panel.commit.is_none() {
            self.want_pull_patches(window, cx);
        }
        if let Some(panel) = self.pull_panel_mut() {
            panel.tools.asked_picks |= want_picks;
            panel.tools.asked_runs |= want_runs;
        }
        if self.fleet.is_none() {
            let runs = want_runs.then(|| mock_runs(&manifest, number, cx));
            if let Some(panel) = self.pull_panel_mut() {
                if want_picks {
                    panel.tools.picks = Some(Ok(shared::mock_tools().into_iter().map(|tool| Pick { id: tool.id, name: tool.name, said: tool.said, first: tool.first }).collect()));
                }
                if let Some(runs) = runs {
                    panel.tools.runs = Some(runs);
                }
            }
            self.keep_ticking(cx);
            return;
        }
        if want_picks {
            self.get(
                format!("/review_tools/{}", encoded(&manifest)),
                window,
                cx,
                Box::new(move |this, answer, _, cx| {
                    let read = answer.and_then(|bytes| ipc::decode::<ReviewTools>("ReviewTools", &bytes).map_err(|why| why.to_string())).map(|tools| {
                        shared::tools_of(&tools).into_iter().map(|tool| Pick { id: tool.id, name: tool.name, said: tool.said, first: tool.first }).collect::<Vec<_>>()
                    });
                    if let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) {
                        panel.tools.picks = Some(read);
                    }
                    cx.notify();
                }),
            );
        }
        if want_runs {
            self.get(
                format!("/review_runs/{}/{number}", encoded(&manifest)),
                window,
                cx,
                Box::new(move |this, answer, _, cx| {
                    let read = answer.and_then(|bytes| ipc::decode::<ReviewRuns>("ReviewRuns", &bytes).map_err(|why| why.to_string()));
                    if let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) {
                        match read {
                            Ok(runs) => {
                                panel.tools.runs = Some(runs.runs);
                                panel.tools.runs_said = None;
                            }
                            // Said, not taken for no runs: a run he left going may be there.
                            Err(why) => {
                                panel.tools.runs.get_or_insert_with(Vec::new);
                                panel.tools.runs_said = Some(format!("The runs on this pull request could not be read: {why}"));
                            }
                        }
                    }
                    this.keep_ticking(cx);
                    cx.notify();
                }),
            );
        }
    }

    /// A tool's box: ticked or not, kept for the repository across panels.
    pub(super) fn tick_pull_tool(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(manifest) = panel.pull.manifest.clone() else { return };
        let mut ticks = ticked(&manifest, panel.tools.listed(), cx);
        if !ticks.remove(id) {
            ticks.insert(id.to_string());
        }
        cx.default_global::<Kept>().ticks.insert(manifest, ticks);
        cx.notify();
    }

    /// A row pressed: only its tool's findings are shown, and a second press shows them all again.
    pub(super) fn only_pull_tool(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(panel) = self.pull_panel_mut() {
            panel.tools.only = if panel.tools.only.as_deref() == Some(id) { None } else { Some(id.to_string()) };
        }
        cx.notify();
    }

    /// Run N ticked: one run for each ticked tool, in the rail's order.
    pub(super) fn run_ticked_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let Some(manifest) = panel.pull.manifest.clone() else { return };
        let ticks = ticked(&manifest, panel.tools.listed(), cx);
        let ids: Vec<String> = panel.tools.listed().iter().filter(|one| ticks.contains(&one.id)).map(|one| one.id.clone()).collect();
        for id in ids {
            self.run_pull_tool(&id, window, cx);
        }
    }

    /// One tool runs on this pull request, again whatever is kept. Fleet answers the run at once, and the rest arrives
    /// as `review_run.changed`; a run already going is answered as it stands.
    pub(super) fn run_pull_tool(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel().filter(|panel| !panel.tools.pressing.contains(id)) else { return };
        let (Some(manifest), number) = (panel.pull.manifest.clone(), panel.pull.number) else { return };
        let Some(tool) = panel.tools.pick_of(id).cloned() else { return };
        let head = panel.page().and_then(|page| page.head.clone());
        if let Some(panel) = self.pull_panel_mut() {
            panel.tools.said = None;
        }
        if self.fleet.is_none() {
            self.mock_start(&manifest, number, head.as_deref().unwrap_or("mock"), &tool, cx);
            self.keep_ticking(cx);
            cx.notify();
            return;
        }
        if let Some(panel) = self.pull_panel_mut() {
            panel.tools.pressing.insert(tool.id.clone());
        }
        let (harness, model) = (panel.tools.harness.clone(), panel.tools.model.clone());
        let body = ipc::encode(&StartReviewRun { number, kind: ReviewRunKind::Tool, name: tool.id.clone(), again: true, place: None, finding: None, since: None, harness, model });
        self.post(format!("/review_runs/{}", encoded(&manifest)), body, window, cx, self.tool_answered(number, tool.id));
        cx.notify();
    }

    /// Stop: the tool's run on this pull request ends, and Fleet gives its bay back.
    pub(super) fn stop_pull_tool(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel().filter(|panel| !panel.tools.pressing.contains(id)) else { return };
        let (Some(manifest), number) = (panel.pull.manifest.clone(), panel.pull.number) else { return };
        if self.fleet.is_none() {
            if let Some(run) = mock_stop(&manifest, number, id, cx) {
                self.land_pull_run(run);
            }
            cx.notify();
            return;
        }
        if let Some(panel) = self.pull_panel_mut() {
            panel.tools.pressing.insert(id.to_string());
            panel.tools.said = None;
        }
        let body = ipc::encode(&StopReviewRun { number, kind: ReviewRunKind::Tool, name: id.to_string() });
        self.post(format!("/review_stops/{}", encoded(&manifest)), body, window, cx, self.tool_answered(number, id.to_string()));
        cx.notify();
    }

    /// What a Run or a Stop does with Fleet's answer: the run lands, or its refusal is said.
    fn tool_answered(&self, number: u64, id: String) -> super::wire::Done {
        Box::new(move |this, answer, _, cx| {
            let read = answer.and_then(|bytes| ipc::decode::<ReviewRun>("ReviewRun", &bytes).map_err(|why| why.to_string()));
            match read {
                Ok(run) => {
                    this.land_pull_run(run);
                }
                Err(why) => {
                    if let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) {
                        panel.tools.said = Some(why);
                    }
                }
            }
            if let Some(panel) = this.pull_panel_mut().filter(|panel| panel.pull.number == number) {
                panel.tools.pressing.remove(&id);
            }
            this.keep_ticking(cx);
            cx.notify();
        })
    }

    /// Open in Files: Files in front, the finding's file current, its lines marked and scrolled to once drawn.
    pub(super) fn open_finding_in_files(&mut self, path: &str, start: u64, end: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.pull_tab(PullTab::Files, window, cx);
        if let Some(panel) = self.pull_panel_mut() {
            panel.current = Some(path.to_string());
            panel.land = Some(super::pr_files::Landing { path: path.to_string(), start, end: end.max(start), old: false, due: Rc::new(Cell::new(true)) });
        }
        self.want_pull_patches(window, cx);
        cx.notify();
    }

    /// While a run goes, its time is drawn again each second; the hand stops once none goes or the panel closes.
    fn keep_ticking(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel_mut().filter(|panel| panel.tools.going() && !panel.tools.ticking.get()) else { return };
        let ticking = panel.tools.ticking.clone();
        ticking.set(true);
        let number = panel.pull.number;
        panel.tools._tick = Some(cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let on = this
                    .update(cx, |this, cx| {
                        let on = this.pull_panel().is_some_and(|panel| panel.pull.number == number && panel.tools.going());
                        if on {
                            cx.notify();
                        }
                        on
                    })
                    .unwrap_or(false);
                if !on {
                    break;
                }
            }
            ticking.set(false);
        }));
    }

    /// A run lands on the open panel when it is this pull request's.
    pub(super) fn land_pull_run(&mut self, run: ReviewRun) -> bool {
        let mut landed = false;
        for panel in self.pull_panels_mut().filter(|panel| panel.pull.manifest.as_deref() == Some(run.manifest_id.as_str()) && panel.pull.number == run.number) {
            shared::land_run(panel.tools.runs.get_or_insert_with(Vec::new), run.clone());
            landed = true;
        }
        landed
    }

    /// `review_run.changed`: each run lands on the open pull request, and the panel notifies once for the batch. A gap
    /// in the stream reads its runs again.
    pub(super) fn review_runs_moved(&mut self, moved: &crate::fleet::ReviewRunsMoved, window: &mut Window, cx: &mut Context<Self>) {
        let mut landed = false;
        for run in &moved.runs {
            landed |= self.land_pull_run(run.clone());
        }
        if moved.lost {
            for at in self.pull_tabs() {
                self.with_pull(Some(at), |this| {
                    if let Some(panel) = this.pull_panel_mut() {
                        panel.tools.asked_runs = false;
                    }
                    this.want_pull_tools(window, cx);
                });
            }
        }
        if landed {
            self.keep_ticking(cx);
        }
        if landed || moved.lost {
            cx.notify();
        }
    }

    /// The mock Fleet: a queued run lands at once, then runs, then ends on its own clock, whether or not a panel is open.
    fn mock_start(&mut self, manifest: &str, number: u64, head: &str, tool: &Pick, cx: &mut Context<Self>) {
        let key = format!("{manifest}#{number}");
        let clock = cx.background_executor().now();
        let kept = cx.default_global::<Kept>();
        kept.epoch.get_or_insert(clock);
        if kept.mock.get(&key).is_some_and(|runs| runs.iter().any(|run| run.name == tool.id && going(run.state))) {
            return;
        }
        let run = ReviewRun {
            manifest_id: ipc::ManifestId::carried(manifest),
            number,
            kind: ReviewRunKind::Tool,
            name: tool.id.clone(),
            head: head.into(),
            since: None,
            state: ReviewRunState::Queued,
            started_at: mock_now(cx).to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
            finished_at: None,
            failed: None,
            result: None,
            cost_micros: None,
        };
        let held = cx.default_global::<Kept>().mock.entry(key.clone()).or_default();
        shared::land_run(held, run.clone());
        self.land_pull_run(run.clone());
        let (ends_after, answer) = mock_answer(&tool.id);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(MOCK_QUEUED_FOR).await;
            let running = ReviewRun { state: ReviewRunState::Running, ..run.clone() };
            if !mock_moved(&this, cx, &key, &run, running.clone()) {
                return;
            }
            cx.background_executor().timer(ends_after.saturating_sub(MOCK_QUEUED_FOR)).await;
            let ended = match answer {
                Ok(findings) => ReviewRun { state: ReviewRunState::Done, result: Some(ReviewResult::Findings { findings }), ..running.clone() },
                Err(why) => ReviewRun { state: ReviewRunState::Failed, failed: Some(why.into()), ..running.clone() },
            };
            mock_moved(&this, cx, &key, &running, ended);
        })
        .detach();
    }

    /// Review tools: a rail of the repository's tools, each with its box, state, figure and own button, and Run N
    /// ticked at its foot.
    pub(super) fn pull_tools_rail(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> gpui::Stateful<gpui::Div> {
        let tools = &panel.tools;
        let muted = look.color(token::FG_MUTED);
        let head = panel.page().and_then(|page| page.head.as_deref());
        let latest = tools.runs.as_deref().map(latest_runs).unwrap_or_default();
        let manifest = panel.pull.manifest.clone().unwrap_or_default();
        let ticks = ticked(&manifest, tools.listed(), cx);
        let now = if self.fleet.is_none() { mock_now(cx) } else { chrono::Utc::now() };
        let body: Vec<AnyElement> = match &tools.picks {
            None => vec![super::pr_panel::stand_ins(look, "pull-tools-reading", &[0.8, 0.6, 0.7])],
            Some(Err(why)) => vec![div().px(look.length(token::SPACE_3)).text_size(look.length(token::TEXT_XS)).text_color(muted).child(SharedString::from(why.clone())).into_any_element()],
            Some(Ok(picks)) if picks.is_empty() => vec![div().px(look.length(token::SPACE_3)).text_size(look.length(token::TEXT_XS)).text_color(muted).child("No review tool is set up for this repository").into_any_element()],
            Some(Ok(picks)) => picks.iter().map(|tool| self.rail_row(tool, latest.get(tool.id.as_str()).copied(), head, ticks.contains(&tool.id), tools, now, look, cx)).collect(),
        };
        let count = tools.listed().iter().filter(|one| ticks.contains(&one.id)).count();
        let said = format!("Run {count} ticked");
        let run = labelled(
            small_button(look, "pull-tools-run", &said, true, count > 0)
                .w_full()
                .tooltip(tip("Runs each ticked tool on this pull request and keeps what it finds. Nothing is posted"))
                .when(count > 0, |button| button.on_click(cx.listener(|this, _, window, cx| this.run_ticked_tools(window, cx)))),
            Role::Button,
            said,
        );
        div()
            .id("pull-tools-rail")
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .py(look.length(token::SPACE_3))
            .bg(look.color(token::BG_RAISED))
            .border_r(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(
                div()
                    .px(look.length(token::SPACE_3))
                    .pb(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_SM))
                    .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                    .child("Review tools"),
            )
            .child(div().px(look.length(token::SPACE_3)).pb(look.length(token::SPACE_2)).child(self.review_agent_button(tools, look, cx)))
            .children(body)
            .child(div().px(look.length(token::SPACE_3)).pt(look.length(token::SPACE_2)).child(run))
    }

    /// What the review agent button says: its face, and its name.
    fn review_agent_said(&self, tools: &Tools) -> (String, String) {
        let shown = match &tools.harness {
            None => "Project's choice".to_string(),
            Some(harness) => {
                let models = self.composer.catalog.models.as_ref();
                let runs_on = models.map(|models| models.runs_on.as_slice()).unwrap_or_default();
                let (offered, default) = (models.map(|models| models.offered.as_slice()), models.map_or("", |models| models.default.as_str()));
                let (shown, _) = agent_trigger(runs_on, Some(harness), (offered, default), tools.model.as_deref(), None);
                shown
            }
        };
        (shown.clone(), format!("Review agent {shown}"))
    }

    /// The agent and model the runs from this rail are asked on, the project's until he picks another.
    fn review_agent_button(&self, tools: &Tools, look: &Look, cx: &Context<Self>) -> AnyElement {
        let (shown, name) = self.review_agent_said(tools);
        let picked = tools.harness.is_some();
        let pick = labelled(
            div()
                .id("pull-tools-agent")
                .flex_1()
                .min_w_0()
                .h(look.length(token::H_CONTROL_SM))
                .px(look.length(token::SPACE_2))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("The agent and model these runs are asked on"))
                .child(glyph(look, "bot", Size::Small, look.color(token::FG_MUTED)))
                .child(div().flex_1().min_w_0().truncate().child(shown))
                .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_MUTED)))
                .on_click(cx.listener(|this, _, window, cx| this.open_review_agent(window, cx))),
            Role::ComboBox,
            name,
        );
        let back = picked.then(|| {
            labelled(
                icon_button(look, "pull-tools-agent-reset", "rotate-ccw", "Runs on the project's choice again".into())
                    .on_click(cx.listener(|this, _, _, cx| {
                        if let Some(panel) = this.pull_panel_mut() {
                            panel.tools.harness = None;
                            panel.tools.model = None;
                        }
                        cx.notify();
                    })),
                Role::Button,
                "Use the project's choice",
            )
        });
        div().flex().items_center().gap(look.length(token::SPACE_1)).child(pick).children(back).into_any_element()
    }

    /// The agent menu under the review agent button: the harnesses on the left, the picked one's models on the right.
    pub(super) fn open_review_agent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (_, name) = self.review_agent_said(&panel.tools);
        let (harness, model) = (panel.tools.harness.clone(), panel.tools.model.clone());
        let Some(at) = super::head::drawn(window, cx, Role::ComboBox, &name).map(super::head::below_left) else { return };
        let models = self.composer.catalog.models.as_ref();
        let (offered, default) = (models.map(|models| models.offered.clone()), models.map(|models| models.default.clone()).unwrap_or_default());
        let runs_on = models.map(|models| models.runs_on.clone()).unwrap_or_default();
        let picker = cx.new(|cx| TunePicker::new(offered, default, model, None, at, cx).with_harnesses(runs_on, harness).below().without_effort().over(4));
        let tuned = cx.subscribe_in(&picker, window, |this, _, tuned: &Tuned, _, cx| {
            if let Some(panel) = this.pull_panel_mut() {
                panel.tools.harness = tuned.harness.clone();
                panel.tools.model = tuned.model.clone();
            }
            cx.notify();
        });
        let install = cx.subscribe_in(&picker, window, |this, _, asked: &InstallAsked, window, cx| this.open_review_setup(asked.harness.clone(), window, cx));
        self.show_review_tuner(picker, vec![tuned, install], window, cx);
    }

    /// Install pressed in the review agent menu: the install and sign-in sheet stands in its place.
    fn open_review_setup(&mut self, harness: String, window: &mut Window, cx: &mut Context<Self>) {
        let fleet = self.fleet.clone();
        let sheet = cx.new(|cx| crate::harness_setup::HarnessSetupSheet::new(harness, fleet, window, cx));
        let done = cx.subscribe_in(&sheet, window, |this, _, done: &crate::harness_setup::SetUp, _, cx| {
            if let Some(one) = this.composer.catalog.models.as_mut().and_then(|models| models.runs_on.iter_mut().find(|one| one.name == done.harness)) {
                one.installed = true;
            }
            cx.notify();
        });
        self.show_review_tuner(sheet, vec![done], window, cx);
    }

    fn show_review_tuner<T: gpui::Render + gpui::EventEmitter<gpui::DismissEvent> + gpui::Focusable>(&mut self, view: gpui::Entity<T>, mut subs: Vec<gpui::Subscription>, window: &mut Window, cx: &mut Context<Self>) {
        let back = window.focused(cx);
        subs.push(cx.subscribe_in(&view, window, move |this, _, _: &gpui::DismissEvent, window, cx| {
            if let Some(panel) = this.pull_panel_mut() {
                panel.tools.tuner = None;
            }
            if let Some(back) = &back {
                window.focus(back, cx);
            }
            cx.notify();
        }));
        let keys = gpui::Focusable::focus_handle(view.read(cx), cx);
        window.defer(cx, move |window, cx| window.focus(&keys, cx));
        if let Some(panel) = self.pull_panel_mut() {
            panel.tools.tuner = Some((view.into(), subs));
        }
        cx.notify();
    }

    /// The review agent menu or install sheet, when one is open, for the Job's popups.
    pub(super) fn review_tuner(&self) -> Option<AnyElement> {
        self.pull_panel().and_then(|panel| panel.tools.tuner.as_ref()).map(|(view, _)| view.clone().into_any_element())
    }

    /// One tool's row: [box] [state] [name] [figure] [button], the columns kept where a row lacks one.
    #[allow(clippy::too_many_arguments)]
    fn rail_row(&self, tool: &Pick, run: Option<&ReviewRun>, head: Option<&str>, on: bool, tools: &Tools, now: chrono::DateTime<chrono::Utc>, look: &Look, cx: &Context<Self>) -> AnyElement {
        let stand = stand_of(run, head);
        let (icon, hue, word, said) = stand_look(&stand);
        let id = tool.id.clone();
        let only = tools.only.as_deref() == Some(tool.id.as_str());
        let accent = look.color(token::ACCENT);
        let tick = {
            let id = id.clone();
            labelled(
                div()
                    .id(SharedString::from(format!("pull-tool-tick:{}", tool.id)))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::SPACE_4))
                    .rounded(look.length(token::RADIUS_SM))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(if on { accent } else { look.color(token::BORDER_STRONG) })
                    .bg(if on { accent } else { gpui::transparent_black() })
                    .cursor_pointer()
                    .aria_toggled(if on { Toggled::True } else { Toggled::False })
                    .children(on.then(|| glyph(look, "check", Size::Small, look.color(token::TEXT_ON_ACCENT))))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.tick_pull_tool(&id, cx);
                    })),
                Role::CheckBox,
                tool.name.clone(),
            )
        };
        let state = labelled(
            div().id(SharedString::from(format!("pull-tool-state:{}", tool.id))).flex_none().tooltip(tip(said)).child(glyph(look, icon, Size::Small, look.color(hue))),
            Role::Image,
            format!("{} {word}", tool.name),
        );
        let figure = match (&stand, run) {
            (Stand::Queued | Stand::Running, Some(run)) => clock_of(&run.started_at, now).map(|clock| (format!("Running for {clock}"), clock)),
            (Stand::Found(count) | Stand::Older(_, Some(count)), _) if *count > 0 => Some((if *count == 1 { "1 finding".to_string() } else { format!("{count} findings") }, count.to_string())),
            _ => None,
        };
        let figure = div()
            .flex_none()
            .w(look.length(token::SPACE_8))
            .flex()
            .justify_end()
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .children(figure.map(|(named, shown)| labelled(div().id(SharedString::from(format!("pull-tool-figure:{}", tool.id))).tooltip(tip(named.clone())).child(shown), Role::Status, named)));
        let pressing = tools.pressing.contains(&tool.id);
        let at_head = run.is_some_and(|run| head.is_none_or(|head| head == run.head));
        let (glyph_name, named, said): (&'static str, String, String) = match stand {
            Stand::Queued | Stand::Running => ("x", format!("Stop {}", tool.said), format!("Stops reading the pull request with {}", tool.said)),
            _ if at_head => ("refresh-cw", format!("Run {} again", tool.said), format!("Reads the pull request for {} again", tool.said)),
            _ => ("play", format!("Run {}", tool.said), format!("Reads the pull request for {}", tool.said)),
        };
        let stop = glyph_name == "x";
        let button = {
            let id = id.clone();
            labelled(
                icon_button(look, SharedString::from(format!("pull-tool-act:{}", tool.id)), glyph_name, said.into())
                    .when(pressing, |button| button.opacity(0.5))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        if stop {
                            this.stop_pull_tool(&id, window, cx);
                        } else {
                            this.run_pull_tool(&id, window, cx);
                        }
                    })),
                Role::Button,
                named,
            )
        };
        let hover = look.color(token::BG_HOVER);
        let ground = if only { look.color(token::SURFACE_ROW_SELECTED) } else { gpui::transparent_black() };
        labelled(
            div()
                .id(SharedString::from(format!("pull-tool:{}", tool.id)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .h(look.length(token::H_ROW_ACTION))
                .px(look.length(token::SPACE_3))
                .bg(ground)
                .cursor_pointer()
                .when(!only, move |row| row.hover(move |style| style.bg(hover)))
                .tooltip(tip(format!("Reads the pull request for {}. A press shows only what it found", tool.said)))
                .on_click(cx.listener(move |this, _, _, cx| this.only_pull_tool(&id, cx)))
                .child(tick)
                .child(state)
                .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).child(SharedString::from(tool.name.clone())))
                .child(figure)
                .child(button),
            Role::ListItem,
            tool.name.clone(),
        )
        .into_any_element()
    }

    /// The right side's head: why runs could not be read or a press was refused, a live row for each going run, then
    /// every tool's findings, worst first. Nothing to show, nothing drawn.
    pub(super) fn pull_findings(&self, panel: &PullPanel, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let tools = &panel.tools;
        let head = panel.page().and_then(|page| page.head.as_deref());
        let named = |id: &str| tools.pick_of(id).map_or_else(|| id.to_string(), |one| one.name.clone());
        let shown = |id: &str| tools.only.as_deref().is_none_or(|only| only == id);
        let mut latest: Vec<&ReviewRun> = tools.runs.as_deref().map(latest_runs).unwrap_or_default().into_values().filter(|run| shown(&run.name)).collect();
        // In the rail's order, so a live row and a tie in severity keep their tool's place.
        let order = |run: &ReviewRun| tools.listed().iter().position(|one| one.id == run.name).unwrap_or(usize::MAX);
        latest.sort_by_key(|run| (order(*run), run.name.clone()));
        let said: Vec<AnyElement> = [tools.runs_said.as_ref(), tools.said.as_ref()]
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(at, why)| {
                labelled(
                    div()
                        .id(SharedString::from(format!("pull-tools-said:{at}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .text_color(look.color(token::FG_MUTED))
                        .child(glyph(look, "circle-x", Size::Small, look.color(token::RUN_FAILED)))
                        .child(SharedString::from(why.clone())),
                    Role::Status,
                    why.clone(),
                )
                .into_any_element()
            })
            .collect();
        let live: Vec<AnyElement> = latest.iter().filter(|run| going(run.state)).map(|run| self.live_row(run, &named(&run.name), look, cx)).collect();
        let patches = panel.patches_key().and_then(|key| self.panes.patches.get(&key)).and_then(|read| read.as_ref().ok());
        let mut found: Vec<(&ReviewRun, usize, &ReviewFinding)> = latest
            .iter()
            .filter(|run| run.state == ReviewRunState::Done)
            .flat_map(|run| findings_of(*run).unwrap_or_default().iter().enumerate().map(move |(at, finding)| (*run, at, finding)))
            .collect();
        found.sort_by_key(|(_, _, finding)| severity_rank(finding.severity));
        let cards: Vec<AnyElement> = found
            .into_iter()
            .map(|(run, at, finding)| {
                // The head's lines are the run's only where it read this head.
                let lines = patches.filter(|_| head.is_none_or(|head| head == run.head)).and_then(|patches| lines_around(patches, &finding.at.path, finding.at.start, finding.at.end));
                finding_card(&run.name, &named(&run.name), at, finding, lines, true, look, cx)
            })
            .collect();
        if said.is_empty() && live.is_empty() && cards.is_empty() {
            return None;
        }
        Some(
            labelled(
                div().id("pull-findings").flex().flex_col().gap(look.length(token::SPACE_3)).children(said).children(live).children(cards),
                Role::Region,
                "Findings",
            )
            .into_any_element(),
        )
    }

    /// A going run: its tool reading the pull request, on the live tint with a hairline in the hue, and Stop.
    fn live_row(&self, run: &ReviewRun, name: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let hue = look.color(token::STATUS_RUNNING);
        let said = if run.state == ReviewRunState::Queued { format!("{name} is queued") } else { format!("{name} is reading the pull request") };
        let mark = glyph(look, "loader-circle", Size::Small, hue).with_animation(
            SharedString::from(format!("pull-live-mark:{}", run.name)),
            Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.35, 1.)),
            |mark, at| mark.opacity(at),
        );
        let id = run.name.clone();
        let stop = labelled(
            small_button(look, SharedString::from(format!("pull-live-stop:{}", run.name)), "Stop", false, true)
                .tooltip(tip("Ends the run and gives its bay back. Nothing it read is kept"))
                .on_click(cx.listener(move |this, _, window, cx| this.stop_pull_tool(&id, window, cx))),
            Role::Button,
            "Stop",
        );
        labelled(
            div()
                .id(SharedString::from(format!("pull-live:{}", run.name)))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::PHASE_LIVE_BG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::PHASE_LIVE_EDGE))
                .text_size(look.length(token::TEXT_SM))
                .child(mark)
                .child(div().flex_1().min_w_0().truncate().child(SharedString::from(said.clone())))
                .child(stop),
            Role::Group,
            said,
        )
        .into_any_element()
    }
}

/// A finding: severity, title and tool on one line, the code around its line, what it says, and where it is with
/// Open in Files.
/// `with_foot` keeps its place and Open in Files, which the Review tab draws and Files does not need.
fn finding_card(run: &str, tool: &str, at: usize, finding: &ReviewFinding, lines: Option<Vec<Line>>, with_foot: bool, look: &Look, cx: &Context<JobView>) -> AnyElement {
    let (icon, word, hue, said) = severity_look(finding.severity);
    let ink = look.color(hue);
    let key = format!("{run}:{at}");
    let chip = labelled(state_chip(look, format!("pull-finding-severity:{key}"), icon, said.to_string(), word, hue), Role::Status, format!("{word} severity"));
    let head = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .child(chip)
        .child(div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(finding.title.clone())))
        .child(div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child(SharedString::from(tool.to_string())));
    let place = place_of(finding);
    let code = lines.filter(|lines| !lines.is_empty()).map(|lines| code_around(&key, &place, &lines, ink, look));
    let body = div().px(look.length(token::SPACE_3)).text_color(look.color(token::FG_MUTED)).child(shared::markdown(format!("pull-finding-body:{key}"), &finding.body, look));
    let (path, start, end) = (finding.at.path.clone(), finding.at.start, finding.at.end);
    let open_named = format!("Open {place} in Files");
    let open = labelled(
        small_button(look, SharedString::from(format!("pull-finding-open:{key}")), "Open in Files", false, true)
            .tooltip(tip("Shows the file in Files, at this line"))
            .on_click(cx.listener(move |this, _, window, cx| this.open_finding_in_files(&path, start, end, window, cx))),
        Role::Button,
        open_named,
    );
    let foot = with_foot.then(|| div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .border_t(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
        .child(div().flex_1().min_w_0().truncate().font_family(mono(look)).text_size(look.length(token::TEXT_XS)).text_color(look.color(token::ACCENT)).child(SharedString::from(place)))
        .child(open));
    labelled(
        div()
            .id(SharedString::from(format!("pull-finding:{key}")))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .overflow_hidden()
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .bg(look.color(token::BG_RAISED))
            .child(head)
            .children(code)
            .child(body.when(!with_foot, |body| body.pb(look.length(token::SPACE_3))))
            .children(foot),
        Role::Article,
        finding.title.clone(),
    )
    .into_any_element()
}

/// The lines around a finding, numbered in a gutter: added lines in the diff's colours, and the finding's own lines
/// tinted in its severity's hue inside a hairline of it.
fn code_around(key: &str, place: &str, lines: &[Line], ink: Hsla, look: &Look) -> AnyElement {
    let row = |line: &Line| {
        let (ground, text) = if line.added { (Some(look.color(token::DIFF_ADD_BG)), look.color(token::DIFF_ADD_FG)) } else { (None, look.color(token::DIFF_CONTEXT)) };
        div()
            .flex()
            .when_some(ground.filter(|_| !line.own), |row, ground| row.bg(ground))
            .child(div().flex_none().w(look.length(token::SPACE_8)).pr(look.length(token::SPACE_2)).flex().justify_end().text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(line.number.to_string())))
            .child(div().flex_1().min_w_0().whitespace_nowrap().text_color(text).child(SharedString::from(line.text.clone())))
            .into_any_element()
    };
    let before: Vec<AnyElement> = lines.iter().take_while(|line| !line.own).map(row).collect();
    let own: Vec<AnyElement> = lines.iter().filter(|line| line.own).map(row).collect();
    let after: Vec<AnyElement> = lines.iter().skip_while(|line| !line.own).skip_while(|line| line.own).map(row).collect();
    labelled(
        div()
            .id(SharedString::from(format!("pull-finding-code:{key}")))
            .mx(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_1))
            .overflow_x_scroll()
            .rounded(look.length(token::RADIUS_SM))
            .bg(look.color(token::BG_SUNKEN))
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_full()
                    .children(before)
                    .child(div().flex().flex_col().rounded(look.length(token::RADIUS_SM)).bg(ink.opacity(0.14)).border(look.length(token::BORDER_WIDTH)).border_color(ink).children(own))
                    .children(after),
            ),
        Role::Group,
        format!("Code around {place}"),
    )
    .into_any_element()
}

/// The glyph the Review tab's label carries while a run of the pull request is queued or running.
pub(super) fn going_mark(look: &Look) -> AnyElement {
    labelled(
        div().id("pull-tab-review-going").flex_none().tooltip(tip("A review tool is running on this pull request")).child(glyph(look, "loader-circle", Size::Small, look.color(token::STATUS_RUNNING))),
        Role::Image,
        "Review tools running",
    )
    .into_any_element()
}

/// How long the mock keeps a run queued before it runs.
const MOCK_QUEUED_FOR: Duration = Duration::from_millis(600);

/// When the mock ends a tool's run, after its press, and what it answers: findings on the lines of the `job-pulls`
/// fixture's patches, or why it failed.
fn mock_answer(tool: &str) -> (Duration, Result<Vec<ReviewFinding>, &'static str>) {
    let at = |path: &str, start: u64, end: u64| ipc::ReviewPlace { path: path.into(), side: ipc::DiffSide::Right, start, end };
    let finding = |title: &str, body: &str, severity: ReviewSeverity, place: ipc::ReviewPlace| ReviewFinding { title: title.into(), body: body.into(), severity, at: place, comment: String::new() };
    const FORGE: &str = "apps/desktop/src/main/forge.ts";
    const SETTINGS: &str = "crates/config/settings.toml";
    match tool {
        "bugs" => (
            Duration::from_secs(9),
            Ok(vec![
                finding("The setting is read on every link", "`settings()` is called each time a link opens. Read it once when the window opens.", ReviewSeverity::Low, at(FORGE, 31, 31)),
                finding("A link with a fragment skips the panel", "`isPullRequest` reads the address whole, so `/pull/2209#discussion` is not matched and opens in the browser.", ReviewSeverity::High, at(FORGE, 32, 32)),
                finding("Nothing opens when the panel cannot", "`openInPanel` has no fallback. Open the browser when it refuses.", ReviewSeverity::Medium, at(FORGE, 88, 88)),
            ]),
        ),
        "risks" => (Duration::from_secs(60), Ok(vec![finding("An unknown value opens the browser unsaid", "A value other than `armada` or `browser` falls through with no warning.", ReviewSeverity::Medium, at(SETTINGS, 16, 16))])),
        "api-breaking-changes" => (Duration::from_millis(2_500), Err("The agent did not answer: the call ran past its time")),
        "user-impact" => (Duration::from_secs(4), Ok(vec![finding("The panel width has no control in Settings", "`width` is read from the file alone, so nobody finds it.", ReviewSeverity::Low, at(SETTINGS, 19, 19))])),
        _ => (Duration::from_secs(3), Ok(Vec::new())),
    }
}

/// The mock Fleet's runs on a pull request: what it kept, or on first asking one tool read at an older commit.
fn mock_runs(manifest: &str, number: u64, cx: &mut App) -> Vec<ReviewRun> {
    let clock = cx.background_executor().now();
    let kept = cx.default_global::<Kept>();
    kept.epoch.get_or_insert(clock);
    let older = ReviewRun {
        manifest_id: ipc::ManifestId::carried(manifest),
        number,
        kind: ReviewRunKind::Tool,
        name: "practices".into(),
        head: "e41f0c2a9b7d5e3f1a2b3c4d5e6f7a8b9c0d1e2f".into(),
        since: None,
        state: ReviewRunState::Done,
        started_at: "2026-12-03T16:20:00Z".into(),
        finished_at: Some("2026-12-03T16:21:00Z".into()),
        failed: None,
        result: Some(ReviewResult::Findings { findings: Vec::new() }),
        cost_micros: None,
    };
    kept.mock.entry(format!("{manifest}#{number}")).or_insert_with(|| vec![older]).clone()
}

/// The mock Fleet stops a going run, as `stop_review_run` does.
fn mock_stop(manifest: &str, number: u64, id: &str, cx: &mut App) -> Option<ReviewRun> {
    let now = mock_now(cx).to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    let runs = cx.default_global::<Kept>().mock.get_mut(&format!("{manifest}#{number}"))?;
    let run = runs.iter_mut().find(|run| run.name == id && going(run.state))?;
    run.state = ReviewRunState::Stopped;
    run.finished_at = Some(now);
    Some(run.clone())
}

/// A mock run moves on, unless it moved some other way since (a stop): kept, then landed on an open panel.
fn mock_moved(this: &gpui::WeakEntity<JobView>, cx: &mut gpui::AsyncApp, key: &str, was: &ReviewRun, now: ReviewRun) -> bool {
    let moved = cx.update(|cx| {
        let Some(runs) = cx.default_global::<Kept>().mock.get_mut(key) else { return false };
        let Some(held) = runs.iter_mut().find(|run| run.name == was.name && run.started_at == was.started_at && run.state == was.state) else { return false };
        *held = now.clone();
        true
    });
    if moved {
        let _ = this.update(cx, |this, cx| {
            if this.land_pull_run(now) {
                this.keep_ticking(cx);
                cx.notify();
            }
        });
        return true;
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(name: &str, head: &str, at: &str, state: ReviewRunState) -> ReviewRun {
        ReviewRun {
            manifest_id: ipc::ManifestId::carried("mock-01"),
            number: 2209,
            kind: ReviewRunKind::Tool,
            name: name.into(),
            head: head.into(),
            since: None,
            state,
            started_at: at.into(),
            finished_at: None,
            failed: None,
            result: None,
            cost_micros: None,
        }
    }

    #[test]
    fn each_tool_keeps_its_newest_run_at_any_head_and_an_older_one_says_its_commit() {
        let runs = [
            run("bugs", "a1", "2026-11-20T10:00:00Z", ReviewRunState::Done),
            run("bugs", "a1", "2026-11-20T11:00:00Z", ReviewRunState::Running),
            ReviewRun { result: Some(ReviewResult::Findings { findings: Vec::new() }), ..run("risks", "old0000", "2026-11-20T09:00:00Z", ReviewRunState::Done) },
        ];
        let latest = latest_runs(&runs);
        assert_eq!(latest["bugs"].state, ReviewRunState::Running);
        assert_eq!(stand_of(Some(latest["bugs"]), Some("a1")), Stand::Running);
        assert_eq!(stand_of(Some(latest["risks"]), Some("a1")), Stand::Older("old0000".into(), Some(0)), "a run from another head is kept, marked older");
        assert_eq!(stand_of(None, Some("a1")), Stand::NotRun);
        let stopped = run("bugs", "a1", "2026-11-20T12:00:00Z", ReviewRunState::Stopped);
        assert_eq!(stand_of(Some(&stopped), Some("a1")), Stand::Stopped);
    }

    #[test]
    fn the_code_around_a_finding_is_two_lines_either_side_on_the_heads_side() {
        let patches = PullRequestFilePatches {
            files: vec![ipc::PullRequestFilePatch {
                manifest_id: ipc::ManifestId::carried("armada"),
                number: 2209,
                path: "forge.ts".into(),
                patch: Some("@@ -30,7 +30,9 @@\n export function openLink(address: string) {\n-  return shell.openExternal(address);\n+  const where = settings().links.openPullRequestsIn;\n+  if (where === \"armada\" && isPullRequest(address)) return openInPanel(address);\n+  return shell.openExternal(address);\n }\n".into()),
                said: None,
                blob: None,
            }],
        };
        let lines = lines_around(&patches, "forge.ts", 32, 32).expect("line 32 is in the patch");
        assert_eq!(lines.iter().map(|line| line.number).collect::<Vec<_>>(), [30, 31, 32, 33, 34], "two above and two below, no removed line");
        assert_eq!(lines.iter().filter(|line| line.own).map(|line| line.number).collect::<Vec<_>>(), [32]);
        assert!(lines[2].added && !lines[0].added);
        assert!(lines[2].text.starts_with("  if (where"), "the diff's mark is not part of the code");
        assert_eq!(lines_around(&patches, "forge.ts", 88, 88), None, "a line outside the patch draws no code");
    }

    /// #2209, its Review tab in front, drawn wide.
    fn review_tab(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        use super::super::parts_fold::{redraw, rooted_job};
        let (view, cx) = rooted_job(cx, "job-pulls", "mock-01", gpui::size(gpui::px(2400.), gpui::px(1100.)), |_| {});
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(PullTab::Review, window, cx);
        });
        redraw(cx);
        (view, cx)
    }

    fn found(cx: &mut gpui::VisualTestContext, role: Role, name: &str) -> bool {
        cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).is_some())
    }

    /// The mock's clock moved on, and the panel drawn again.
    fn later(cx: &mut gpui::VisualTestContext, seconds: u64) {
        cx.executor().advance_clock(Duration::from_secs(seconds));
        cx.run_until_parked();
        super::super::parts_fold::redraw(cx);
    }

    fn runs_of(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> Vec<ReviewRun> {
        view.read_with(cx, |view, _| view.pull_panel().and_then(|panel| panel.tools.runs.clone()).unwrap_or_default())
    }

    #[gpui::test]
    fn the_rail_lists_the_tools_with_the_first_ones_ticked(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = review_tab(cx);
        assert!(found(cx, Role::Region, "Review tools"), "the rail");
        assert!(found(cx, Role::CheckBox, "Possible bugs") && found(cx, Role::CheckBox, "Risks"), "each tool has its box");
        assert!(found(cx, Role::Button, "Run 2 ticked"), "the tools run first come ticked");
        assert!(found(cx, Role::Image, "Possible bugs not run"), "a tool never run says so");
        assert!(found(cx, Role::Image, "This repo's practices from an older commit"), "a result from an older commit is kept, marked");
    }

    #[gpui::test]
    fn ticking_several_and_run_starts_one_run_for_each_ticked_tool(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::redraw;
        let (view, cx) = review_tab(cx);
        view.update_in(cx, |view, window, cx| {
            view.tick_pull_tool("api-breaking-changes", cx);
            view.run_ticked_tools(window, cx);
        });
        redraw(cx);
        let mut started: Vec<String> = runs_of(&view, cx).into_iter().filter(|run| going(run.state)).map(|run| run.name).collect();
        started.sort();
        assert_eq!(started, ["api-breaking-changes", "bugs", "risks"]);
        assert!(found(cx, Role::Image, "Review tools running"), "the Review tab's label says a run goes");
        later(cx, 1);
        assert!(found(cx, Role::Group, "Possible bugs is reading the pull request"), "a live row for each running tool");
        later(cx, 2);
        assert!(found(cx, Role::Image, "API breaking changes failed"), "a failure is a glyph on its row");
    }

    #[gpui::test]
    fn stop_ends_a_running_tool_and_its_row_offers_run_again(cx: &mut gpui::TestAppContext) {
        let (view, cx) = review_tab(cx);
        view.update_in(cx, |view, window, cx| view.run_pull_tool("risks", window, cx));
        later(cx, 1);
        view.update_in(cx, |view, window, cx| view.stop_pull_tool("risks", window, cx));
        super::super::parts_fold::redraw(cx);
        let risks = runs_of(&view, cx).into_iter().find(|run| run.name == "risks").expect("the run");
        assert_eq!(risks.state, ReviewRunState::Stopped);
        assert!(found(cx, Role::Image, "Risks stopped"));
        assert!(!found(cx, Role::Group, "Risks is reading the pull request"));
        assert!(found(cx, Role::Button, "Run risks again"));
    }

    #[gpui::test]
    fn a_run_going_when_the_panel_closes_shows_its_result_when_it_opens_again(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::redraw;
        let (view, cx) = review_tab(cx);
        view.update_in(cx, |view, window, cx| view.run_pull_tool("bugs", window, cx));
        later(cx, 1);
        view.update_in(cx, |view, window, cx| view.close_panel(window, cx));
        later(cx, 10);
        view.update_in(cx, |view, window, cx| {
            let pull = view.pulls_of("mock-01", cx).into_iter().find(|pull| pull.number == 2209).expect("the Job holds #2209");
            view.open_pull(pull, window, cx);
            view.pull_tab(PullTab::Review, window, cx);
        });
        redraw(cx);
        assert!(found(cx, Role::Image, "Possible bugs found something"), "the run went on with no panel open");
        assert!(found(cx, Role::Article, "A link with a fragment skips the panel"), "and its findings are read in the tab");
        assert!(found(cx, Role::Group, "Code around apps/desktop/src/main/forge.ts:32"), "with the code around its line");
    }

    #[gpui::test]
    fn open_in_files_lands_on_the_findings_line(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::redraw;
        let (view, cx) = review_tab(cx);
        view.update_in(cx, |view, window, cx| view.run_pull_tool("bugs", window, cx));
        later(cx, 10);
        view.update_in(cx, |view, window, cx| view.open_finding_in_files("apps/desktop/src/main/forge.ts", 32, 32, window, cx));
        redraw(cx);
        assert_eq!(view.read_with(cx, |view, _| view.pull_panel().map(|panel| panel.tab)), Some(PullTab::Files));
        assert!(found(cx, Role::Group, "Line 32 of apps/desktop/src/main/forge.ts"), "the line is marked in Files");
    }

    #[gpui::test]
    fn files_shows_each_finding_under_its_lines(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::redraw;
        let (view, cx) = review_tab(cx);
        view.update_in(cx, |view, window, cx| view.run_pull_tool("bugs", window, cx));
        later(cx, 10);
        view.update_in(cx, |view, window, cx| view.pull_tab(PullTab::Files, window, cx));
        redraw(cx);
        assert!(found(cx, Role::Article, "A link with a fragment skips the panel"), "the finding stands in Files");
        assert!(found(cx, Role::Group, "Line 32 of apps/desktop/src/main/forge.ts, found by Possible bugs"), "its line is outlined in the diff");
        assert!(!found(cx, Role::Button, "Open apps/desktop/src/main/forge.ts:32 in Files"), "and Files offers no Open in Files");
    }
}
