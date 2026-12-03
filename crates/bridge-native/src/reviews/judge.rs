//! Judge on a pull request a Job holds: a press in the page's head asks that Job's Judge to read it, each judge that read
//! it has a mark beside the press, the inbox row carries one mark for them all, and the shown judge's notes stand under
//! Review comments, each with Send to job and Dismiss.
//!
//! **A press or a rule starts a reading, and a note reaches the Job only if he sends it.** The reading rides on the holding Job's
//! record, which the Jobs list keeps current, so nothing here holds a copy of it past the frame that drew it. A pull
//! request no Job holds has no Judge: the Job is the one Fleet asks.

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui::{anchored, deferred, div, point, prelude::*, px, Anchor, AnyElement, App, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, MouseButton, MouseDownEvent, Role, SharedString, Subscription, Task, Window};
use ipc::{JudgeArtifact, JudgeKind, JudgeNote, JudgeNoteHow, JudgeReading, JudgeState};

use super::model::Page;
use super::{Boxed, ReviewsScreen};
use crate::generated::actions::ACTIONS;
use crate::jobs::judging::{mark_face, mark_of_reading, Mark};
use crate::jobs::JobsList;
use crate::keymap::Act;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::titlebar::parts::{glyph, mono, tip, Btn, Weight};

/// The registry's act for the Judge press on a page.
const JUDGE: &str = "review_judge";

/// The Job a walk's mock page names as its holder.
const MOCK_JOB: &str = "mock-holder";

/// How long the walk's mock takes to read, when the press is made.
const MOCK_READ: Duration = Duration::from_millis(1200);

/// The Job holding a pull request: who the Judge is asked through, and what the page calls it.
#[derive(Clone, Debug)]
pub(super) struct Holder {
    pub id: String,
    pub title: String,
}

/// The box a press opened, over the page.
pub(super) struct Open {
    pub number: u64,
    /// Where the words in the box are kept, as every text box on the page keeps them.
    pub keep: String,
    pub field: Boxed,
    /// The row of judge types, one stop for Tab where ← and → move the choice.
    pub chips: FocusHandle,
    pub stop: FocusHandle,
    /// The id of the judge type chosen.
    pub chosen: String,
    /// Fleet's words where the ask was refused.
    pub said: Option<String>,
    pub sending: bool,
}

/// A press waiting on a new reading: the judge type asked, and the id of that judge's reading held at the press.
pub(super) struct Asked {
    pub judge: String,
    pub held: Option<String>,
}

/// One judge on a pull request: its reading, or the press waiting where it has none yet.
pub(super) struct Judged<'a> {
    pub judge: String,
    pub name: String,
    pub reading: Option<&'a JudgeReading>,
    /// A press asked this judge and its new reading has not come.
    pub going: bool,
}

impl Judged<'_> {
    pub fn mark(&self) -> Option<Mark> {
        if self.going {
            return Some(Mark::Reading);
        }
        self.reading.and_then(mark_of_reading)
    }

    /// Where its reading stands, naming the judge, as its mark's tooltip and name say it.
    pub fn said(&self) -> String {
        let name = &self.name;
        match (self.mark(), self.reading) {
            (Some(Mark::Reading), _) => format!("Judge reading as {name}"),
            (Some(mark), _) => mark.said(Some(name.as_str())),
            (None, Some(one)) if one.state == JudgeState::Failed => format!("{name}: {}", one.failed.as_deref().unwrap_or("The Judge could not read it")),
            (None, _) => format!("Judged as {name}"),
        }
    }
}

/// What the page knows of the Judge beyond what the holding Job's record says.
pub(super) struct Judging {
    pub jobs: Option<Entity<JobsList>>,
    /// The walk's readings, by pull request, one a judge type: the mock has no Job to keep them.
    pub mock: HashMap<u64, Vec<JudgeReading>>,
    pub types: crate::judge_types::Held,
    pub open: Option<Open>,
    /// Pull requests asked and not yet answered by a new reading of the judge asked.
    pub asked: HashMap<u64, Asked>,
    /// The judge whose notes the page shows, by pull request, once his press on a mark chose it.
    pub shown: HashMap<u64, String>,
    /// Notes settled here, by reading and note, until Fleet's record says so.
    pub settled: HashMap<String, JudgeNoteHow>,
    /// Why Send or Dismiss was refused, by pull request.
    pub refused: HashMap<u64, String>,
    /// Readings whose notes were shown, so Fleet is told once.
    pub marked: HashSet<String>,
    pub mock_runs: HashMap<u64, Task<()>>,
    pub watch: Option<Subscription>,
}

impl Judging {
    pub fn new(mock: HashMap<u64, Vec<JudgeReading>>) -> Self {
        Judging {
            jobs: None,
            mock,
            types: Default::default(),
            open: None,
            asked: HashMap::new(),
            shown: HashMap::new(),
            settled: HashMap::new(),
            refused: HashMap::new(),
            marked: HashSet::new(),
            mock_runs: HashMap::new(),
            watch: None,
        }
    }
}

/// The key the registry gives an act, as a tooltip says it.
fn shortcut_of(id: &str) -> &'static str {
    ACTIONS.iter().find(|row| row.id == id).map_or("", |row| row.shortcut)
}

/// `path` of `path:12` or `path:12-20`: where a note's place names a file.
fn path_of(place: &str) -> &str {
    let place = place.trim();
    match place.rsplit_once(':') {
        Some((path, line)) if !line.is_empty() && line.chars().all(|ch| ch.is_ascii_digit() || ch == '-') => path,
        _ => place,
    }
}

impl ReviewsScreen {
    /// The Jobs list the holding Jobs' records are read from. Called where the screen is built beside it.
    pub fn watch_jobs(&mut self, list: Entity<JobsList>, cx: &mut Context<Self>) {
        self.judging.watch = Some(cx.observe(&list, |this, _, cx| {
            this.judge_answered(cx);
            cx.notify();
        }));
        self.judging.jobs = Some(list);
    }

    /// A press waits on a new reading of the judge it asked; once the record holds one, the wait is over.
    fn judge_answered(&mut self, cx: &mut Context<Self>) {
        let done: Vec<u64> = self
            .judging
            .asked
            .iter()
            .filter(|(number, asked)| self.judge_readings(**number, cx).iter().any(|one| crate::judge_types::judge_of(one) == asked.judge && Some(&one.id) != asked.held.as_ref()))
            .map(|(number, _)| *number)
            .collect();
        for number in done {
            self.judging.asked.remove(&number);
        }
    }

    /// The Job holding a pull request, as the list's row or the walk's page names it.
    pub(super) fn holder_of(&self, number: u64) -> Option<Holder> {
        match &self.live {
            Some(live) => live.pulls.get(&number)?.row.holder.as_ref().map(|holder| Holder { id: holder.id.clone(), title: holder.title.clone() }),
            None => self.pages.get(&number)?.holder.clone().map(|title| Holder { id: MOCK_JOB.to_string(), title }),
        }
    }

    /// Every judge's reading of a pull request by the Job holding it: Fleet keeps one a judge type, so a judge a rule ran
    /// stands beside the one pressed.
    pub(super) fn judge_readings<'a>(&'a self, number: u64, cx: &'a App) -> Vec<&'a JudgeReading> {
        let held: Vec<&JudgeReading> = if self.is_live() {
            let id = number.to_string();
            let record = self.holder_of(number).and_then(|holder| self.judging.jobs.as_ref()?.read(cx).record(&holder.id));
            record.map(|record| record.judge_readings.iter().filter(|one| one.artifact.kind == JudgeKind::PullRequest && one.artifact.id == id).collect()).unwrap_or_default()
        } else {
            self.judging.mock.get(&number).map(|held| held.iter().collect()).unwrap_or_default()
        };
        crate::judge_types::one_each(held)
    }

    /// The judges of a pull request, each with its reading, and the judge a press asked where it has none yet.
    pub(super) fn judges_of<'a>(&'a self, number: u64, cx: &'a App) -> Vec<Judged<'a>> {
        let asked = self.judging.asked.get(&number);
        let mut all: Vec<Judged<'a>> = self
            .judge_readings(number, cx)
            .into_iter()
            .map(|one| {
                let judge = crate::judge_types::judge_of(one).to_string();
                let going = asked.is_some_and(|asked| asked.judge == judge && asked.held.as_deref() == Some(one.id.as_str()));
                Judged { name: crate::judge_types::name_of(one), judge, reading: Some(one), going }
            })
            .collect();
        if let Some(asked) = asked.filter(|asked| !all.iter().any(|one| one.judge == asked.judge)) {
            all.push(Judged { judge: asked.judge.clone(), name: self.judge_type_name(number, &asked.judge, cx), reading: None, going: true });
        }
        all
    }

    /// A judge type's name as the list read for the pull request's Job says it.
    fn judge_type_name(&self, number: u64, judge: &str, cx: &App) -> String {
        let listed = match self.judge_types_read(number, cx) {
            Some(Ok(list)) => list.iter().find(|one| one.id == judge).map(|one| one.name.clone()),
            _ => None,
        };
        listed.unwrap_or_else(|| crate::judge_types::titled(judge))
    }

    /// The judge whose notes the page shows: the one his press chose, else the one asked, else the first with notes not
    /// settled, else the one that read last. Notes stay unsettled once opened, so showing them does not move the choice.
    pub(super) fn judge_shown<'a, 'b>(&self, number: u64, judges: &'b [Judged<'a>]) -> Option<&'b Judged<'a>> {
        let chosen = self.judging.shown.get(&number).and_then(|judge| judges.iter().find(|one| one.judge == *judge));
        let unsettled = |one: &&Judged<'_>| one.reading.is_some_and(|read| read.state == JudgeState::Done && read.notes.iter().any(|note| self.judge_how(read, note).is_none()));
        chosen
            .or_else(|| judges.iter().find(|one| one.going))
            .or_else(|| judges.iter().find(unsettled))
            .or_else(|| judges.iter().filter(|one| one.reading.is_some()).max_by(|a, b| a.reading.map(|one| one.asked_at.as_str()).cmp(&b.reading.map(|one| one.asked_at.as_str()))))
    }

    /// The mark of all the judges where one column holds it: notes waiting, else reading, else clean where every judge
    /// found nothing. Its words name each judge.
    pub(super) fn judge_mark(&self, number: u64, cx: &App) -> Option<(Mark, String)> {
        let judges = self.judges_of(number, cx);
        let marks: Vec<Option<Mark>> = judges.iter().map(Judged::mark).collect();
        let mark = [Mark::Notes, Mark::Reading].into_iter().find(|mark| marks.contains(&Some(*mark))).or_else(|| (!marks.is_empty() && marks.iter().all(|one| *one == Some(Mark::Clean))).then_some(Mark::Clean))?;
        Some((mark, judges.iter().map(Judged::said).collect::<Vec<_>>().join(". ")))
    }

    /// Where the button was last drawn, which the box hangs from and whose own press is not an outside one.
    fn judge_button_at(&self, window: &Window, cx: &App) -> Option<gpui::Bounds<gpui::Pixels>> {
        self.judging.open.as_ref()?;
        cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), Role::Button, "Judge").map(|drawn| drawn.bounds))
    }

    /// The Judge's press in the head, where a Job holds the pull request, its Job in the tooltip and the box under it;
    /// then a mark for each judge that read it, which shows that judge's notes.
    pub(super) fn judge_button(&self, page: &Page, look: &Look, cx: &Context<Self>) -> Option<AnyElement> {
        let holder = self.holder_of(page.number)?;
        let key = shortcut_of(JUDGE);
        let said = format!("Ask the Judge of {} to read it", holder.title);
        let said = if key.is_empty() { said } else { format!("{said} ({key})") };
        let open = self.judging.open.as_ref().is_some_and(|open| open.number == page.number);
        let number = page.number;
        let button = Btn::new("page-judge", "Judge", Weight::Secondary)
            .icon("scale")
            .draw(look, cx)
            .when(open, |button| button.bg(look.color(token::BG_HOVER)))
            .tooltip(tip(said))
            .on_click(cx.listener(|this, _, window, cx| this.toggle_judge(window, cx)));
        let judges = self.judges_of(number, cx);
        let shown = self.judge_shown(number, &judges).map(|one| one.judge.clone());
        let marks: Vec<AnyElement> = judges
            .iter()
            .map(|one| {
                let said = one.said();
                let face = match one.mark() {
                    Some(mark) => mark_face(mark, &format!("page-{number}-{}", one.judge), look),
                    // Read, or failed: the balance as it was, and the tooltip says which.
                    None => glyph("scale", look.length(token::SPACE_3), look.color(token::FG_MUTED)).into_any_element(),
                };
                let judge = one.judge.clone();
                let mark = Btn::new(SharedString::from(format!("page-judge-{number}-{}", one.judge)), one.name.clone(), Weight::Secondary)
                    .draw(look, cx)
                    .when(shown.as_deref() == Some(one.judge.as_str()), |mark| mark.bg(look.color(token::BG_HOVER)))
                    .tooltip(tip(said.clone()))
                    .on_click(cx.listener(move |this, _, _, cx| this.show_judge(number, &judge, cx)))
                    .child(face);
                labelled(mark, Role::Button, said).into_any_element()
            })
            .collect();
        let row = div().flex().items_center().gap(look.length(token::SPACE_1)).child(labelled(button, Role::Button, "Judge")).children(marks);
        Some(row.into_any_element())
    }

    /// A press on a judge's mark: Review comments in front, with that judge's notes.
    pub(super) fn show_judge(&mut self, number: u64, judge: &str, cx: &mut Context<Self>) {
        self.judging.shown.insert(number, judge.to_string());
        self.bring_kind("pr-findings", cx);
        cx.notify();
    }

    /// An inbox row's mark of the judges' readings, in a column of its own so the titles line up.
    pub(super) fn judge_row_mark(&self, number: u64, look: &Look, cx: &App) -> Option<AnyElement> {
        let (mark, said) = self.judge_mark(number, cx)?;
        let face = div().id(SharedString::from(format!("judge-mark-{number}"))).flex().items_center().justify_center().tooltip(tip(said.clone())).child(mark_face(mark, &format!("row-{number}"), look));
        Some(labelled(face, Role::Image, said).into_any_element())
    }

    // ---- The box -----------------------------------------------------------------------------------------

    /// The press, or its key: the box opens under the button, or shuts.
    pub(super) fn toggle_judge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(number) = self.open.filter(|number| self.holder_of(*number).is_some()) else { return };
        if self.judging.open.as_ref().is_some_and(|open| open.number == number) {
            self.close_judge(true, window, cx);
        } else {
            self.open_judge(number, window, cx);
        }
    }

    fn open_judge(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(repository) = self.pages.get(&number).map(|page| page.repository.clone()) else { return };
        let keep = format!("judge:{repository}#{number}");
        let field = self.boxed(&keep, None, 3, 8, window, cx);
        let area = field.state.clone();
        self.judging.open = Some(Open {
            number,
            keep,
            field,
            chips: cx.focus_handle().tab_stop(true),
            stop: cx.focus_handle(),
            chosen: crate::judge_types::DEFAULT.to_string(),
            said: None,
            sending: false,
        });
        self.read_judge_types(number, window, cx);
        area.update(cx, |area, cx| area.focus(window, cx));
        cx.notify();
    }

    pub(super) fn close_judge(&mut self, refocus: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.judging.open = None;
        if refocus {
            window.focus(&self.within, cx);
        }
        cx.notify();
    }

    /// The key the types of a pull request are held under, and where they are read for.
    pub(super) fn judge_place(&self, number: u64, cx: &App) -> Option<(String, Option<String>)> {
        let Some(live) = &self.live else { return Some(("mock".to_string(), None)) };
        let holder = self.holder_of(number)?;
        let record = self.judging.jobs.as_ref().and_then(|list| list.read(cx).record(&holder.id));
        let repository = record.and_then(|record| record.manifest_id.as_ref()).map(|id| id.as_str().to_string()).or_else(|| live.pulls.get(&number).map(|pull| pull.row.manifest.clone()))?;
        let project = record.and_then(|record| record.hosted.as_ref()).and_then(|hosted| hosted.project.clone()).filter(|project| !project.trim().is_empty());
        Some((repository, project))
    }

    /// The types read for the pull request's Job: none yet, or what Fleet said.
    fn judge_types_read(&self, number: u64, cx: &App) -> crate::judge_chips::Read<'_> {
        let (repository, project) = self.judge_place(number, cx)?;
        self.judging.types.read.get(&crate::judge_types::key(&repository, project.as_deref()))
    }

    fn read_judge_types(&mut self, number: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_live() {
            self.live_judge_types(number, window, cx);
        } else if let Some((repository, project)) = self.judge_place(number, cx) {
            self.judging.types.read.insert(crate::judge_types::key(&repository, project.as_deref()), Ok(crate::mock::judge_types(project.as_deref())));
        }
    }

    fn choose_judge_type(&mut self, id: String, cx: &mut Context<Self>) {
        if let Some(open) = self.judging.open.as_mut() {
            open.chosen = id;
        }
        cx.notify();
    }

    /// ← and → move the choice one type along the row; the ends hold.
    fn step_judge_type(&mut self, delta: isize, cx: &mut Context<Self>) {
        let Some(open) = self.judging.open.as_ref() else { return };
        let Some(Ok(list)) = self.judge_types_read(open.number, cx) else { return };
        if let Some(id) = crate::judge_chips::stepped(list, &open.chosen, delta) {
            crate::ui_sounds::moved();
            self.choose_judge_type(id, cx);
        }
    }

    /// The box under the button: the judge types, what to look at in particular, and Judge. Drawn over the page, where
    /// nothing clips it.
    pub(super) fn render_judge_box(&self, look: &Look, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let open = self.judging.open.as_ref().filter(|open| self.open == Some(open.number))?;
        let page = self.pages.get(&open.number)?;
        self.holder_of(open.number)?;
        let key = format!("pr-{}", open.number);
        let read = self.judge_types_read(open.number, cx);
        let shown = !matches!(read, Some(Ok(list)) if list.is_empty());
        let chips = shown.then(|| {
            crate::judge_chips::chips(
                &key,
                read,
                &open.chosen,
                &open.chips,
                look,
                cx,
                |this: &mut Self, id, window, cx| {
                    this.choose_judge_type(id, cx);
                    if let Some(open) = this.judging.open.as_ref() {
                        window.focus(&open.chips, cx);
                    }
                },
                |this: &mut Self, delta, _, cx| this.step_judge_type(delta, cx),
            )
        });
        let wide = look.length(token::SIDEBAR_DEFAULT) * 1.6;
        let at = self.judge_button_at(window, cx).map_or(point(px(0.), px(0.)), |bounds| point(bounds.origin.x, bounds.origin.y + bounds.size.height));
        let margin = look.length(token::SPACE_2);
        let area = open.field.state.clone();
        let stops = (open.chips.clone(), open.stop.clone(), chips.is_some());
        let field = crate::judge_chips::prompt_field(&key, &open.field.state, look);
        let go = labelled(
            Btn::new("judge-run", "Judge", Weight::Primary)
                .pending(open.sending)
                .draw(look, cx)
                .track_focus(&open.stop)
                .on_click(cx.listener(|this, _, window, cx| this.run_judge(window, cx))),
            Role::Button,
            "Judge",
        );
        let title = format!("Judge #{} {}", page.number, page.title);
        let panel = labelled(
            div()
                .id("judge-pop")
                .occlude()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .w(wide)
                .max_w_full()
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_OVERLAY))
                .shadow(look.shadows(token::SHADOW_OVERLAY))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    // A key made in the box is not heard by the page under it, except a letter, which a Mac hands to the
                    // box's input only once no listener has stopped it.
                    let typed = &event.keystroke;
                    let letter = typed.key_char.is_some() && !(typed.modifiers.control || typed.modifiers.platform || typed.modifiers.function);
                    if !letter || matches!(typed.key.as_str(), "escape" | "tab") {
                        cx.stop_propagation();
                    }
                    if typed.key == "escape" {
                        this.close_judge(true, window, cx);
                    } else if typed.key == "tab" {
                        // Tab goes round the box: its field, the judge types, then Judge.
                        let mut order = vec![gpui::Focusable::focus_handle(area.read(cx), cx)];
                        order.extend(stops.2.then(|| stops.0.clone()));
                        order.push(stops.1.clone());
                        trap_tab(&order, typed.modifiers.shift, window, cx);
                    }
                }))
                .on_mouse_down_out(cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    // A press on the button itself is its own toggle, not an outside press.
                    if !this.judge_button_at(window, cx).is_some_and(|bounds| bounds.contains(&event.position)) {
                        this.close_judge(false, window, cx);
                    }
                }))
                .child(div().min_w_0().truncate().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(SharedString::from(title)))
                .children(chips)
                .child(div().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Anything in particular?"))
                .child(field)
                .children(open.said.clone().map(|why| crate::judge_chips::refusal(look, &key, why.into())))
                .child(div().flex().justify_end().child(go)),
            Role::Dialog,
            "Judge",
        );
        let at = point(at.x, at.y + look.length(token::SPACE_1));
        Some(deferred(anchored().anchor(Anchor::TopLeft).position(at).snap_to_window_with_margin(margin).child(panel)).with_priority(1).into_any_element())
    }

    /// Ask the Judge: the button reads as reading in this frame, and Fleet's reading replaces it.
    pub(super) fn run_judge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.judging.open.as_ref().filter(|open| !open.sending) else { return };
        let number = open.number;
        let (Some(holder), Some(page)) = (self.holder_of(number), self.pages.get(&number)) else { return };
        let artifact = JudgeArtifact { kind: JudgeKind::PullRequest, id: number.to_string(), title: page.title.clone() };
        let prompt = open.field.state.read(cx).value().trim().to_string();
        let judge = match self.judge_types_read(number, cx) {
            Some(Ok(list)) => crate::judge_chips::chosen_in(list, &open.chosen).map(|one| one.id.clone()),
            _ => None,
        };
        // A press that names no type reads as Adversarial, so that is the judge whose new reading it waits on.
        let asked = judge.clone().unwrap_or_else(|| crate::judge_types::DEFAULT.to_string());
        let held = self.judge_readings(number, cx).into_iter().find(|one| crate::judge_types::judge_of(one) == asked).map(|one| one.id.clone());
        self.judging.shown.insert(number, asked.clone());
        self.judging.asked.insert(number, Asked { judge: asked, held });
        if let Some(open) = self.judging.open.as_mut() {
            open.sending = true;
            open.said = None;
        }
        if self.is_live() {
            self.live_judge_ask(holder, artifact, prompt, judge, window, cx);
        } else {
            let run = cx.spawn(async move |this, cx| {
                cx.background_executor().timer(MOCK_READ).await;
                let _ = this.update(cx, |this, cx| {
                    this.judging.asked.remove(&number);
                    this.judge_asked_done(number, cx);
                });
            });
            self.judging.mock_runs.insert(number, run);
        }
        cx.notify();
    }

    /// Fleet took the ask: the box goes, with the words in it.
    pub(super) fn judge_asked_done(&mut self, number: u64, cx: &mut Context<Self>) {
        if let Some(open) = self.judging.open.take_if(|open| open.number == number) {
            crate::drafts::clear(&open.keep, cx);
        }
        cx.notify();
    }

    /// Fleet refused: the box stays with its words, and Fleet's reason stands in it.
    pub(super) fn judge_asked_refused(&mut self, number: u64, why: String, cx: &mut Context<Self>) {
        self.judging.asked.remove(&number);
        if let Some(open) = self.judging.open.as_mut().filter(|open| open.number == number) {
            open.sending = false;
            open.said = Some(why);
        }
        cx.notify();
    }

    /// A key of the registry made on the page.
    pub(super) fn on_review_act(&mut self, act: &Act, window: &mut Window, cx: &mut Context<Self>) {
        if act.is(JUDGE) && self.open.is_some_and(|number| self.holder_of(number).is_some()) {
            self.toggle_judge(window, cx);
        } else {
            cx.propagate();
        }
    }

    // ---- The notes ---------------------------------------------------------------------------------------

    /// Judged as the type: the shown judge's notes under Review comments, a header band in the Judge's hue over them. A
    /// reading going says so, a failed one says why, and one with nothing to say says that.
    pub(super) fn judge_section(&mut self, page: &Page, look: &Look, cx: &mut Context<Self>) -> Option<AnyElement> {
        let holder = self.holder_of(page.number)?;
        let judges = self.judges_of(page.number, cx);
        let (reading, going) = self.judge_shown(page.number, &judges).map(|one| (one.reading.cloned(), one.going))?;
        let hue = look.color(token::STATUS_AWAITING_REVIEW);
        let name = reading.as_ref().filter(|_| !going).map(crate::judge_types::name_of);
        let head = match &name {
            Some(name) => format!("Judged as {name}"),
            None => "Judge".to_string(),
        };
        if let Some(reading) = reading.as_ref().filter(|one| !going && one.state == JudgeState::Done && !one.notes.is_empty()) {
            self.judge_read(&holder, reading, cx);
        }
        let mark = reading.as_ref().filter(|_| !going).and_then(mark_of_reading).or(going.then_some(Mark::Reading));
        let body: Vec<AnyElement> = match reading.as_ref().filter(|_| !going) {
            None => vec![self.judge_line("judge-reading", "Judge reading", false, look)],
            Some(one) => match one.state {
                JudgeState::Reading => vec![self.judge_line("judge-reading", "Judge reading", false, look)],
                JudgeState::Failed => vec![self.judge_line("judge-failed", one.failed.as_deref().unwrap_or("The Judge could not read it"), true, look)],
                JudgeState::Done if one.notes.is_empty() => vec![self.judge_line("judge-clean", "Nothing missed", false, look)],
                JudgeState::Done => one.notes.iter().map(|note| self.judge_note(&holder, one, note, page, look, cx)).collect(),
            },
        };
        let refused = self.judging.refused.get(&page.number).cloned().map(|why| crate::judge_chips::refusal(look, "judge-note", why.into()));
        let band = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .px(look.length(token::SPACE_3))
            .py(look.length(token::SPACE_2))
            .bg(hue.opacity(0.14))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(hue.opacity(0.3))
            .rounded_t(super::card_inner_radius(look))
            .child(glyph("scale", look.length(token::SPACE_4), hue))
            .child(labelled(
                div().id("judge-head").flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).text_color(hue).child(SharedString::from(head.clone())),
                Role::Heading,
                head.clone(),
            ))
            .children(mark.map(|mark| div().flex_none().child(mark_face(mark, &format!("section-{}", page.number), look))));
        Some(
            labelled(
                div()
                    .id("judge-notes")
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .rounded(look.length(token::RADIUS_LG))
                    .border(look.length(token::BORDER_WIDTH))
                    .border_color(hue.opacity(0.45))
                    .bg(look.color(token::STATUS_AWAITING_REVIEW_BG))
                    .child(band)
                    .child(div().flex().flex_col().gap(look.length(token::SPACE_2)).p(look.length(token::SPACE_3)).children(body).children(refused)),
                Role::Group,
                head,
            )
            .into_any_element(),
        )
    }

    /// One line of the section: a state, in words.
    fn judge_line(&self, id: &'static str, said: &str, failed: bool, look: &Look) -> AnyElement {
        labelled(
            div()
                .id(id)
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(if failed { token::STATUS_COMPLETED_FAILED } else { token::FG_MUTED }))
                .child(SharedString::from(said.to_string())),
            Role::Status,
            said.to_string(),
        )
        .into_any_element()
    }

    /// How a note stands: Fleet's record says, else what was pressed here.
    fn judge_how(&self, reading: &JudgeReading, note: &JudgeNote) -> Option<JudgeNoteHow> {
        note.settled.as_ref().map(|settled| settled.how).or_else(|| self.judging.settled.get(&format!("{}/{}", reading.id, note.id)).copied())
    }

    /// One note: its claim and where it is, with Send to job and Dismiss, or, once settled, one muted line.
    fn judge_note(&self, holder: &Holder, reading: &JudgeReading, note: &JudgeNote, page: &Page, look: &Look, cx: &mut Context<Self>) -> AnyElement {
        let hue = look.color(token::STATUS_AWAITING_REVIEW);
        let mark = format!("{}-{}", reading.id, note.id);
        if let Some(how) = self.judge_how(reading, note) {
            let (icon, said) = match how {
                JudgeNoteHow::Sent => ("arrow-right", "Sent"),
                JudgeNoteHow::Dismissed => ("ban", "Dismissed"),
            };
            return labelled(
                div()
                    .id(SharedString::from(format!("judge-settled-{mark}")))
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_SUBTLE))
                    .child(div().id(SharedString::from(format!("judge-settled-mark-{mark}"))).flex_none().tooltip(tip(said)).child(glyph(icon, look.length(token::SPACE_4), look.color(token::FG_MUTED))))
                    .child(div().min_w_0().truncate().child(SharedString::from(note.claim.clone()))),
                Role::Group,
                format!("Note {}: {}", said.to_lowercase(), note.claim),
            )
            .into_any_element();
        }
        // The file the note is about, where the page holds it: a press opens Files there.
        let path = note.cites.iter().map(String::as_str).chain(note.r#where.as_deref()).map(path_of).find(|path| page.files.iter().any(|file| file.path == *path)).map(str::to_string);
        let place = note.r#where.clone().or_else(|| note.cites.first().cloned());
        let place = place.map(|place| match path {
            Some(path) => {
                let said = format!("Open {path} in Files");
                labelled(
                    div()
                        .id(SharedString::from(format!("judge-where-{mark}")))
                        .min_w_0()
                        .truncate()
                        .cursor_pointer()
                        .font_family(mono(look))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(look.color(token::ACCENT))
                        .hover(|style| style.underline())
                        .tooltip(tip(said.clone()))
                        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                        .on_click(cx.listener(move |this, _, window, cx| this.show_file(&path, window, cx)))
                        .child(SharedString::from(place)),
                    Role::Button,
                    said,
                )
                .into_any_element()
            }
            None => labelled(
                div()
                    .id(SharedString::from(format!("judge-where-{mark}")))
                    .min_w_0()
                    .truncate()
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .tooltip(tip(place.clone()))
                    .child(SharedString::from(place.clone())),
                Role::Label,
                format!("Where: {place}"),
            )
            .into_any_element(),
        });
        let act = |id: &'static str, said: &'static str, name: String, hint: String, weight: Weight, how: JudgeNoteHow| {
            let (holder, reading, note) = (holder.id.clone(), reading.id.clone(), note.id.clone());
            let number = page.number;
            labelled(
                Btn::new(SharedString::from(format!("{id}-{mark}")), said, weight)
                    .draw(look, cx)
                    .tooltip(tip(hint))
                    .on_click(cx.listener(move |this, _, window, cx| this.settle_judge_note(number, &holder, &reading, &note, how, window, cx))),
                Role::Button,
                name,
            )
        };
        labelled(
            div()
                .id(SharedString::from(format!("judge-note-{mark}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .min_w_0()
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(hue.opacity(0.45))
                .bg(look.color(token::BG_RAISED))
                .child(div().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child(SharedString::from(note.claim.clone())))
                .children(place)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .flex_wrap()
                        .gap(look.length(token::SPACE_1))
                        .child(act("judge-send", "Send to job", format!("Send to {}", holder.title), format!("Goes to {} as your message", holder.title), Weight::Secondary, JudgeNoteHow::Sent))
                        .child(act("judge-dismiss", "Dismiss", format!("Dismiss: {}", note.claim), "Leaves it unsent".to_string(), Weight::Ghost, JudgeNoteHow::Dismissed)),
                ),
            Role::Group,
            format!("Note: {}", note.claim),
        )
        .into_any_element()
    }

    /// Send a note to the Job or put it away. It reads as settled in this frame; a refusal takes it back.
    #[allow(clippy::too_many_arguments)]
    fn settle_judge_note(&mut self, number: u64, holder: &str, reading: &str, note: &str, how: JudgeNoteHow, window: &mut Window, cx: &mut Context<Self>) {
        self.judging.settled.insert(format!("{reading}/{note}"), how);
        self.judging.refused.remove(&number);
        if self.is_live() {
            self.live_judge_settle(number, holder, reading, note, how, window, cx);
        }
        cx.notify();
    }

    /// The notes are shown, so they are read: Fleet is told once per reading.
    fn judge_read(&mut self, holder: &Holder, reading: &JudgeReading, cx: &mut Context<Self>) {
        if reading.read || !self.judging.marked.insert(reading.id.clone()) || !self.is_live() {
            return;
        }
        let (holder, reading) = (holder.id.clone(), reading.id.clone());
        let me = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = me.update(cx, |this, cx| this.live_judge_read(&holder, &reading, cx));
        });
    }
}

/// Tab inside the box goes round its own stops, forward or back, and never out to what is behind it.
fn trap_tab(order: &[FocusHandle], back: bool, window: &mut Window, cx: &mut App) {
    let Some(last) = order.len().checked_sub(1) else { return };
    let at = order.iter().position(|stop| stop.contains_focused(window, cx));
    let next = match (at, back) {
        (Some(at), false) => (at + 1) % (last + 1),
        (Some(at), true) => (at + last) % (last + 1),
        (None, false) => 0,
        (None, true) => last,
    };
    window.focus(&order[next], cx);
    cx.stop_propagation();
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext, VisualTestContext};

    use super::super::live::{map, Pull, Row};
    use super::*;

    /// A reading of `artifact` of `kind`, asked at `asked_at`, as Fleet's record would carry it.
    fn reading(id: &str, kind: &str, artifact: &str, asked_at: &str) -> JudgeReading {
        let wire = format!(r#"{{"id":"{id}","artifact":{{"kind":"{kind}","id":"{artifact}","title":"T"}},"prompt":"","state":"done","asked_at":"{asked_at}","read":false,"notes":[]}}"#);
        ipc::decode::<JudgeReading>("a reading", wire.as_bytes()).expect("a reading")
    }

    fn pull(holder: Option<&str>) -> Pull {
        Pull {
            row: Row {
                manifest: "ledger-api".into(),
                repository: "harbor/ledger-api".into(),
                title: "Say which stage of an invoice failed".into(),
                branch: "mira/fix".into(),
                author: "mira".into(),
                holder: holder.map(|id| ipc::PullReviewHolder { id: id.to_string(), title: "The holder".into() }),
                address: String::new(),
                draft: false,
                head: String::new(),
            },
            facts: map::Facts::default(),
            notes: Vec::new(),
            finds: map::Finds::default(),
        }
    }

    /// The window's outermost element, which clears the book of what was drawn each frame, as the app's own root does: without
    /// it a label drawn once stays found after the page stops drawing it.
    struct Rooted(Entity<ReviewsScreen>);

    impl Render for Rooted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::labels::label_root(div().size_full().child(self.0.clone()))
        }
    }

    /// A live page of pull requests 2231, held by a Job whose record carries `readings`, and 2232, held by none.
    fn page_of_a_holder(readings: Vec<JudgeReading>, cx: &mut TestAppContext) -> (Entity<ReviewsScreen>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let mut record = crate::mock::jobs("jobs-screens").expect("the fixture decodes").into_iter().next().expect("a Job");
        record.judge_readings = readings;
        let job = record.id.as_str().to_string();
        let list = cx.new(|cx| JobsList::mock(&[record], cx));
        let fleet = cx.update(|cx| cx.new(crate::fleet::FleetConnection::idle));
        let mut held = None;
        let (_, cx) = cx.add_window_view(|window, cx| {
            let reviews = cx.new(|cx| ReviewsScreen::live(&fleet, window, cx));
            held = Some(reviews.clone());
            Rooted(reviews)
        });
        let reviews = held.expect("the page was made");
        reviews.update(cx, |reviews, cx| {
            reviews.watch_jobs(list, cx);
            reviews.pages.insert(2231, crate::reviews::mock::page(2231).expect("a mock page"));
            let live = reviews.live.as_mut().expect("a live page");
            live.pulls.insert(2231, pull(Some(&job)));
            live.pulls.insert(2232, pull(None));
        });
        (reviews, cx)
    }

    fn reading_of(reviews: &Entity<ReviewsScreen>, number: u64, cx: &mut VisualTestContext) -> Vec<String> {
        reviews.read_with(cx, |reviews, cx| reviews.judge_readings(number, cx).into_iter().map(|one| one.id.clone()).collect())
    }

    /// A finished reading of pull request 2231 by `judge`, with a note waiting where `note` names one.
    fn judged(id: &str, judge: &str, name: &str, note: Option<&str>) -> JudgeReading {
        let notes = note.map(|claim| format!(r#"{{"id":"n1","claim":"{claim}"}}"#)).unwrap_or_default();
        let wire = format!(
            r#"{{"id":"{id}","artifact":{{"kind":"pull_request","id":"2231","title":"T"}},"prompt":"","judge":"{judge}","judge_name":"{name}","state":"done","asked_at":"2026-11-09T10:00:00Z","read":false,"notes":[{notes}]}}"#
        );
        ipc::decode::<JudgeReading>("a reading", wire.as_bytes()).expect("a reading")
    }

    /// The page of 2231 open and drawn, three frames over, as the person sees it.
    fn drawn_open(reviews: &Entity<ReviewsScreen>, cx: &mut VisualTestContext) {
        cx.update(|window, cx| reviews.update(cx, |reviews, cx| reviews.show(2231, window, cx)));
        redraw(cx);
    }

    fn redraw(cx: &mut VisualTestContext) {
        for _ in 0..3 {
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
        }
    }

    fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
        cx.update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), role, name)).map(|one| one.bounds))
    }

    #[gpui::test]
    fn only_a_reading_of_this_pull_request_is_its_reading_and_the_newer_one_wins(cx: &mut TestAppContext) {
        let (reviews, cx) = page_of_a_holder(
            vec![
                reading("job-kind", "job", "2231", "2026-11-09T12:00:00Z"),
                reading("other-number", "pull_request", "2198", "2026-11-09T12:00:00Z"),
                reading("older", "pull_request", "2231", "2026-11-09T10:00:00Z"),
                reading("newer", "pull_request", "2231", "2026-11-09T11:00:00Z"),
                reading("oldest", "pull_request", "2231", "2026-11-08T09:00:00Z"),
            ],
            cx,
        );
        assert_eq!(reading_of(&reviews, 2231, cx), ["newer"], "of one judge's readings of this pull request, the newer is the one; another kind or number is not, however new");
    }

    #[gpui::test]
    fn two_judges_reading_one_pull_request_each_draw_a_mark_in_its_head(cx: &mut TestAppContext) {
        let (reviews, cx) = page_of_a_holder(vec![judged("by-code", "code", "Code", Some("The retry loop has no cap")), judged("by-adversarial", "adversarial", "Adversarial", None)], cx);
        assert_eq!(reading_of(&reviews, 2231, cx), ["by-adversarial", "by-code"], "each judge keeps its own reading, in the order of their names");
        drawn_open(&reviews, cx);
        assert!(drawn(cx, Role::Button, "Judge").is_some(), "the press that asks a judge stands as before");
        let code = drawn(cx, Role::Button, "Judged as Code: notes waiting").expect("Code's mark is drawn, named with its state");
        let adversarial = drawn(cx, Role::Button, "Judged as Adversarial: nothing missed").expect("Adversarial's mark is drawn beside it");
        assert_eq!(code.size.height, adversarial.size.height, "the marks on one line share a height");
        assert_eq!(code.origin.y, adversarial.origin.y, "and a line");
        let row = reviews.read_with(cx, |reviews, cx| reviews.judge_mark(2231, cx));
        assert_eq!(row.map(|(mark, _)| mark), Some(Mark::Notes), "the inbox row's one column says notes wait, since one judge left some");
    }

    #[gpui::test]
    fn a_press_on_one_judges_mark_shows_that_judges_reading_alone(cx: &mut TestAppContext) {
        let (reviews, cx) = page_of_a_holder(vec![judged("by-code", "code", "Code", Some("The retry loop has no cap")), judged("by-adversarial", "adversarial", "Adversarial", None)], cx);
        drawn_open(&reviews, cx);
        assert!(drawn(cx, Role::Heading, "Judged as Code").is_some(), "the notes waiting are the ones shown first");

        let adversarial = drawn(cx, Role::Button, "Judged as Adversarial: nothing missed").expect("Adversarial's mark");
        cx.simulate_click(adversarial.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, Role::Heading, "Judged as Adversarial").is_some(), "the press shows the reading of the judge pressed");
        assert!(drawn(cx, Role::Status, "Nothing missed").is_some(), "which found nothing");
        assert!(drawn(cx, Role::Heading, "Judged as Code").is_none(), "and not the other judge's");
        assert!(drawn(cx, Role::Group, "Note: The retry loop has no cap").is_none(), "nor its notes");

        let code = drawn(cx, Role::Button, "Judged as Code: notes waiting").expect("Code's mark");
        cx.simulate_click(code.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(drawn(cx, Role::Group, "Note: The retry loop has no cap").is_some(), "a press on Code's mark shows its note");
        assert!(drawn(cx, Role::Heading, "Judged as Adversarial").is_none());
    }

    #[gpui::test]
    fn a_job_holding_only_other_readings_has_none_for_this_pull_request(cx: &mut TestAppContext) {
        let (reviews, cx) = page_of_a_holder(vec![reading("job-kind", "job", "2231", "2026-11-09T12:00:00Z"), reading("other-number", "pull_request", "2198", "2026-11-09T12:00:00Z")], cx);
        assert!(reading_of(&reviews, 2231, cx).is_empty(), "a Job's own reading and another pull request's are not this one's");
    }

    #[gpui::test]
    fn a_pull_request_no_job_holds_has_no_judge_and_the_press_does_nothing(cx: &mut TestAppContext) {
        let (reviews, cx) = page_of_a_holder(vec![reading("held", "pull_request", "2231", "2026-11-09T10:00:00Z")], cx);
        let press = Act { id: JUDGE, slot: 0, digit: None };
        reviews.read_with(cx, |reviews, _| {
            assert!(reviews.holder_of(2231).is_some(), "the held one has its Judge");
            assert!(reviews.holder_of(2232).is_none(), "the unheld one has none");
        });
        assert!(reading_of(&reviews, 2232, cx).is_empty());

        reviews.update_in(cx, |reviews, window, cx| {
            reviews.open = Some(2232);
            reviews.on_review_act(&press, window, cx);
        });
        assert!(reviews.read_with(cx, |reviews, _| reviews.judging.open.is_none()), "no box opens over a pull request nobody holds");

        reviews.update_in(cx, |reviews, window, cx| {
            reviews.open = Some(2231);
            reviews.on_review_act(&press, window, cx);
        });
        assert!(reviews.read_with(cx, |reviews, _| reviews.judging.open.as_ref().is_some_and(|open| open.number == 2231)), "the same press over a held one opens it");
    }

    #[test]
    fn a_place_names_its_file_with_or_without_its_line() {
        assert_eq!(path_of("src/webhooks/retry.rs:21"), "src/webhooks/retry.rs");
        assert_eq!(path_of("src/webhooks/retry.rs:21-30"), "src/webhooks/retry.rs");
        assert_eq!(path_of("src/webhooks/retry.rs"), "src/webhooks/retry.rs");
        assert_eq!(path_of("Plan, task Check the token"), "Plan, task Check the token");
    }
}
