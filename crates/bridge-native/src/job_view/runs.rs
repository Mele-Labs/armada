//! The items that group rows: runs of calls, subagents, Check runs and Fleet turns (`job-view.md`,
//! A3 to A6).

use std::collections::HashMap;
use std::rc::Rc;

use std::time::Duration;

use chrono::{DateTime, Local, Utc};
use gpui::{div, point, prelude::*, px, Animation, AnimationExt, AnyElement, BoxShadow, Context, Div, FontWeight, Hsla, Role, SharedString, Window};
use ipc::{SessionCheckState, SessionRow, ToolSubagent, ToolSubagentState};

use super::acts::refusal;
use super::calls;
use super::tool_icons::{self, Kind};
use super::agent_mark::agent_mark;
use crate::parts::ticker::{moving, phase};
use super::menus::{notice_entries, teach_entries};
use super::rows::{check_look, chevron, elapsed_words, glyph, mono, tip, Size};
use super::{JobView, Page};
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// The newest lines a running call's command has written, by the call's id. None where it has written none or is no
/// background command.
fn tail_of(tails: &[ipc::TaskTail], call: &str) -> Vec<SharedString> {
    tails.iter().find(|one| one.call == call).map(|one| one.lines.iter().map(|line| SharedString::from(line.clone())).collect()).unwrap_or_default()
}

/// The first sentence of a notice: up to the first line break or `. `, without a closing full stop.
fn summary_of(text: &str) -> String {
    let line = text.lines().next().unwrap_or("");
    let first = line.split(". ").next().unwrap_or(line);
    first.trim_end_matches('.').to_string()
}

/// The clock a running call counts on: the wall's, or on mock data the thread's newest moment, moving
/// on from when the data was read, so a running call reads its own seconds and not the fixture's age.
/// Each mock thread's newest moment, by Job, and when the data was read.
static MOCK_CLOCK: std::sync::OnceLock<(std::collections::HashMap<String, DateTime<Utc>>, std::time::Instant)> = std::sync::OnceLock::new();

pub(super) fn start_mock_clock(threads: &std::collections::HashMap<String, ipc::JobThread>) {
    let newest = threads
        .iter()
        .filter_map(|(job, thread)| {
            let wire = ipc::encode(thread).ok()?;
            let newest = wire.split("\"at\":\"").skip(1).filter_map(|rest| rest.split('"').next().and_then(|at| DateTime::parse_from_rfc3339(at).ok())).map(|at| at.with_timezone(&Utc)).max()?;
            Some((job.clone(), newest))
        })
        .collect();
    let _ = MOCK_CLOCK.set((newest, std::time::Instant::now()));
}

pub(super) fn running_now(job: &str) -> DateTime<Utc> {
    match MOCK_CLOCK.get().and_then(|(newest, read)| newest.get(job).map(|at| (*at, read))) {
        Some((newest, read)) => newest + chrono::Duration::from_std(read.elapsed()).unwrap_or_default(),
        None => Utc::now(),
    }
}

/// One run of the band down a running call's rail.
const RAIL_MS: u64 = 1400;

thread_local! {
    /// When each running call's rail was first drawn, by its key.
    static RAIL_FROM: std::cell::RefCell<std::collections::HashMap<String, std::time::Instant>> = std::cell::RefCell::default();
}

/// Where the band is in its run, 0 to 1, from when the call's rail was first drawn: a new call's band
/// starts at the top, and a list item's redraw, which resets an animation's own start, moves nothing.
fn rail_phase(key: &str) -> f32 {
    let from = RAIL_FROM.with(|from| *from.borrow_mut().entry(key.to_string()).or_insert_with(std::time::Instant::now));
    (from.elapsed().as_millis() as u64 % RAIL_MS) as f32 / RAIL_MS as f32
}

/// What a call's row says: its kind, its phrase, and while it runs, what it works on.
struct Call {
    kind: Kind,
    phrase: String,
    working_on: Option<String>,
    /// Drawn after the phrase: the Job a message went to, as a link, and its name for the row's label.
    peer: Option<(AnyElement, String)>,
    /// A second line that stays once the call is done: a message's summary.
    note: Option<String>,
    /// Under the lines: the picture a `Read` looked at, or a message's words while its row is open.
    below: Option<AnyElement>,
    /// The type of the subagent an `Agent` call started, drawn as its mark before the time.
    agent: Option<String>,
}

/// What a call row opens on a press or Return.
#[derive(Clone)]
enum Opens {
    /// A message's words, under its row, by the fold key.
    Words(String),
    /// The file a `Read`, `Edit` or `Write` named, in the file panel.
    File(String),
    /// The Check run a shell call started, by name and run, in the Check panel.
    Check(String, u64),
}

impl Call {
    fn plain(kind: Kind, phrase: String, working_on: Option<String>) -> Self {
        Self { kind, phrase, working_on, peer: None, note: None, below: None, agent: None }
    }
}

/// One call of a run as the strip and the headline read it.
struct Seen {
    /// Its place among the run's rows.
    at: usize,
    kind: Kind,
    phrase: String,
    /// How long it took, or has taken while it runs.
    time: String,
    running: bool,
}

/// The Job a message went to, by title else name.
fn peer_name(message: &ipc::ToolMessage) -> String {
    message.to.title.clone().filter(|title| !title.trim().is_empty()).unwrap_or_else(|| message.to.name.clone())
}

/// The hue a kind's tile takes; the rest are drawn plain.
fn hue_of(kind: Kind) -> Option<Token> {
    match kind {
        Kind::Read | Kind::Search | Kind::Web => Some(token::TOOL_LOOK),
        Kind::Edit => Some(token::TOOL_CHANGE),
        Kind::Run => Some(token::TOOL_RUN),
        Kind::Agent | Kind::Message | Kind::Other | Kind::Think => None,
    }
}

/// A hue a third of the way to white, for a glyph on its own 15% fill.
pub(super) fn lightened(hue: Hsla) -> Hsla {
    Hsla { l: hue.l + (1. - hue.l) * 0.3, ..hue }
}

/// One call's tile (take A): 20 square, its hue at 15% and its glyph in the hue lightened. The running call's is blue,
/// edged at 45%, with a loader that turns.
fn tile(look: &Look, kind: Kind, running: bool) -> Div {
    let (fill, ink, edge) = if running {
        let blue = look.color(token::STATUS_RUNNING);
        (blue.opacity(0.15), lightened(blue), blue.opacity(0.45))
    } else {
        match hue_of(kind) {
            Some(hue) => {
                let hue = look.color(hue);
                (hue.opacity(0.15), lightened(hue), gpui::transparent_black())
            }
            None => (look.color(token::FG_MUTED).opacity(0.06), look.color(token::FG_MUTED), gpui::transparent_black()),
        }
    };
    let mark = if running {
        let spinner = glyph(look, "loader-circle", Size::Small, ink);
        moving(true, move |at| spinner.with_transformation(gpui::Transformation::rotate(gpui::percentage(at.map_or(0., |seconds| phase(seconds, 1.)))))).into_any_element()
    } else {
        tool_icons::icon(kind, false, ink, look.length(token::SPACE_3))
    };
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_4) + look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_MD))
        .bg(fill)
        .border(look.length(token::BORDER_WIDTH))
        .border_color(edge)
        .child(mark)
}

/// The tile that stands last in a live run's strip while the agent thinks: blue as a running call's, its bubble's dots
/// rising in turn.
fn thinking_tile(look: &Look, id: &str) -> AnyElement {
    let blue = look.color(token::STATUS_RUNNING);
    let name = SharedString::from(format!("call-tile:{id}:thinking"));
    let tile = div()
        .id(name)
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_4) + look.length(token::SPACE_1))
        .rounded(look.length(token::RADIUS_MD))
        .bg(blue.opacity(0.15))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(blue.opacity(0.45))
        .child(tool_icons::icon(Kind::Think, true, lightened(blue), look.length(token::SPACE_3)))
        .tooltip(tip("Thinking"));
    labelled(tile, Role::ListItem, "Thinking").into_any_element()
}

/// How long a headline takes to slide in.
const SLIDE_MS: u64 = 350;

thread_local! {
    /// When each headline was first drawn, by its key.
    static SLID_FROM: std::cell::RefCell<std::collections::HashMap<String, std::time::Instant>> = std::cell::RefCell::default();
}

/// How far a headline has slid in, 0 to 1, from when it was first drawn. A list item's redraw resets an animation's
/// own start, so the headline reads the clock itself and a scroll back to it moves nothing.
fn slide_phase(key: &str) -> f32 {
    let from = SLID_FROM.with(|from| *from.borrow_mut().entry(key.to_string()).or_insert_with(std::time::Instant::now));
    gpui::ease_in_out((from.elapsed().as_millis() as f32 / SLIDE_MS as f32).min(1.))
}

/// A run's two newest thoughts, newest first, each as its row id and words.
fn latest_thoughts(rows: &[SessionRow]) -> (Option<(&str, &str)>, Option<(&str, &str)>) {
    let mut thoughts = rows.iter().rev().filter_map(|row| match row {
        SessionRow::Reasoning { id, text, .. } => Some((id.as_str(), text.as_str())),
        _ => None,
    });
    (thoughts.next(), thoughts.next())
}

/// What a live card's headline says: the run's newest thought, else the running call's phrase, else the last call's.
fn headline_said(latest: Option<&str>, seen: &[Seen]) -> String {
    latest.map(str::to_string).or_else(|| seen.iter().find(|one| one.running).or(seen.last()).map(|one| one.phrase.clone())).unwrap_or_default()
}

/// The card's headline (take A): 14 at 600, wrapping. A newer one slides in from below while the old goes up; while the
/// agent thinks it pulses in opacity, where the mock's shimmer needs a gradient clipped to text.
fn headline(look: &Look, key: &str, text: &str, before: Option<&str>, thinking: bool) -> AnyElement {
    let lift = look.length(token::SPACE_3) + look.length(token::SPACE_1) * 0.5;
    let line = |text: &str| {
        div()
            .w_full()
            .min_w_0()
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(look.color(token::FG_DEFAULT))
            .child(text.lines().next().unwrap_or("").to_string())
    };
    let now = if thinking {
        let (pulse, held) = (look.duration(token::DURATION_PULSE).as_secs_f32().max(0.1), line(text));
        moving(true, move |at| held.opacity(at.map_or(1., |seconds| 0.55 + 0.45 * (0.5 + 0.5 * (phase(seconds, pulse) * std::f32::consts::TAU).sin())))).into_any_element()
    } else {
        line(text).into_any_element()
    };
    // Settled, the headline sits in the flow and wraps to as many lines as it needs; sliding in, it is clipped to one.
    if slide_phase(key) >= 1. {
        return div().flex_1().min_w_0().child(now).into_any_element();
    }
    let layer = |inner: AnyElement| div().absolute().left_0().w_full().child(inner);
    let stack = div().relative().flex_1().min_w_0().h(look.length(token::LEADING_SM)).overflow_hidden();
    let (coming, going) = (key.to_string(), key.to_string());
    stack
        .children(before.map(|old| {
            layer(line(old).into_any_element()).with_animation(SharedString::from(format!("slide-out:{key}")), Animation::new(Duration::from_millis(SLIDE_MS)), move |layer, _| {
                let phase = slide_phase(&going);
                layer.top(-lift * phase).opacity(1. - phase)
            })
        }))
        .child(layer(now).with_animation(SharedString::from(format!("slide-in:{key}")), Animation::new(Duration::from_millis(SLIDE_MS)), move |layer, _| {
            let phase = slide_phase(&coming);
            layer.top(lift * (1. - phase)).opacity(phase)
        }))
        .into_any_element()
}

/// The time a call or a run took, counting each frame while it runs.
fn timer(job: &str, key: &str, at: &ipc::Instant, end: Option<&ipc::Instant>, running: bool, look: &Look) -> AnyElement {
    let (since, job) = (at.clone(), job.to_string());
    let time = div().flex_none().font_family(mono(look)).text_size(look.length(token::TEXT_2XS)).text_color(look.color(token::FG_SUBTLE));
    if running {
        // The count goes on each frame the row is drawn.
        time.with_animation(SharedString::from(format!("count:{key}")), crate::parts::ring::count_animation(), move |time, _| {
            time.child(elapsed_words(since.as_str(), &running_now(&job).to_rfc3339()).unwrap_or_default())
        })
        .into_any_element()
    } else {
        time.children(end.and_then(|end| elapsed_words(at.as_str(), end.as_str()))).into_any_element()
    }
}

/// A thought in an open run: plain words above the calls that followed it.
fn thought_line(id: &str, text: &str, look: &Look) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(format!("thought:{id}")))
            .min_w_0()
            .pt(look.length(token::SPACE_2))
            .pb(look.length(token::SPACE_1) * 0.5)
            .text_size(look.length(token::TEXT_2XS) + gpui::px(0.5))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_MUTED))
            .child(text.to_string()),
        Role::Note,
        text.to_string(),
    )
    .into_any_element()
}

/// One call of an open run: its tile, its phrase and its time, then what stays under it: a message's summary, the
/// picture a `Read` looked at.
#[allow(clippy::too_many_arguments)]
fn call_row(job: &str, key: &str, call: Call, at: &ipc::Instant, end: Option<&ipc::Instant>, running: bool, marks: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)>, look: &Look) -> AnyElement {
    let Call { kind, phrase, working_on: _, peer, note, below, agent } = call;
    let (peer, named) = peer.unzip();
    // A brief is not a verb, so a running agent's row says it runs.
    let said = if running && kind == Kind::Agent { format!("{phrase}, running") } else { phrase.clone() };
    let said = named.map_or(said.clone(), |named| format!("{said} {named}"));
    // The tile and the time stay at the top while the phrase wraps; a one-line phrase is centred on the tile.
    let side = look.length(token::SPACE_4) + look.length(token::SPACE_1);
    let first = div()
        .flex()
        .items_start()
        .gap(look.length(token::SPACE_2))
        .min_w_0()
        .child(tile(look, kind, running))
        .child(
            div()
                .when(peer.is_none(), |words| words.flex_1())
                .min_w_0()
                .min_h(side)
                .flex()
                .items_center()
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(if running { token::FG_DEFAULT } else { token::FG_MUTED }))
                .child(gpui::StyledText::new(SharedString::from(phrase)).with_highlights(marks)),
        )
        .children(peer.map(|peer| div().flex_1().min_w_0().min_h(side).flex().items_center().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).child(peer)))
        .children(agent.map(|agent| div().flex_none().h(side).flex().items_center().child(agent_mark(look, key, &agent))))
        .child(div().flex_none().h(side).flex().items_center().child(timer(job, key, at, end, running, look)));
    let under = look.length(token::SPACE_4) + look.length(token::SPACE_1) + look.length(token::SPACE_2);
    let note = note.map(|line| div().pl(under).min_w_0().truncate().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_XS)).text_color(look.color(token::FG_SUBTLE)).child(line));
    let below = below.map(|below| div().pl(under).pt(look.length(token::SPACE_1)).min_w_0().child(below));
    labelled(
        div().id(SharedString::from(format!("call:{key}"))).flex().flex_col().min_w_0().py(look.length(token::SPACE_1) * 0.5).child(first).children(note).children(below),
        Role::Row,
        said,
    )
    .into_any_element()
}

/// One call (take A, approved 10 Nov): a rail in its kind's colour, its kind's icon, the phrase and the
/// time it took. While it runs a band travels down the rail, the icon moves, the time counts and a
/// second line says what it works on. Done, it is one grey line, the icon on its last frame.
/// `stop` ends the first line: the live fold's newest call carries Stop, as Electron's does.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::too_many_arguments)]
fn tool_row(job: &str, key: &str, call: Call, at: &ipc::Instant, end: Option<&ipc::Instant>, running: bool, stop: Option<AnyElement>, marks: Vec<(std::ops::Range<usize>, gpui::HighlightStyle)>, look: &Look) -> AnyElement {
    let Call { kind, phrase, working_on, peer, note, below, agent } = call;
    let (peer, named) = peer.unzip();
    let ink = match kind {
        Kind::Read | Kind::Search | Kind::Web | Kind::Message | Kind::Other => token::ACCENT,
        Kind::Run | Kind::Think => token::STATUS_RUNNING,
        Kind::Edit => token::STATUS_COMPLETED_SUCCESS,
        Kind::Agent => token::STATUS_AWAITING_REVIEW,
    };
    let side = look.length(token::SPACE_6);
    let gap = side * (10. / 24.);
    let mut rail = div().flex_none().w(gpui::px(3.)).relative().overflow_hidden().bg(look.color(if running { ink } else { token::BORDER_DEFAULT }));
    if running {
        // The sketch's 35% read as a tint on a 3pt rail; at 80% it reads as a band at a glance.
        let band_ink = look.color(token::FG_DEFAULT).opacity(0.8);
        // Still, the rail stands in its kind's colour with no band.
        let from = key.to_string();
        rail = rail.child(moving(true, move |at| {
            div().absolute().left_0().w_full().h(gpui::relative(0.4)).when_some(at, |band, _| band.bg(band_ink).top(gpui::relative(-0.4 + 1.4 * gpui::ease_in_out(rail_phase(&from)))))
        }));
    }
    let time = timer(job, key, at, end, running, look);
    let icon_ink = look.color(if running { ink } else { token::FG_SUBTLE });
    // A brief is not a verb, so a running agent's row says it runs.
    let said = if running && kind == Kind::Agent { format!("{phrase}, running") } else { phrase.clone() };
    let said = named.map_or(said.clone(), |named| format!("{said} {named}"));
    let first = div()
        .flex()
        .items_center()
        .gap(gap)
        .min_w_0()
        .child(match kind {
            Kind::Message => div()
                .id(SharedString::from(format!("{key}:kind")))
                .flex_none()
                .child(tool_icons::icon(kind, running, icon_ink, side))
                .tooltip(tip("Message"))
                .into_any_element(),
            _ => tool_icons::icon(kind, running, icon_ink, side),
        })
        .child(
            div()
                .when(peer.is_none(), |words| words.flex_1())
                .min_w_0()
                .truncate()
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(if running { token::FG_DEFAULT } else { token::FG_MUTED }))
                .child(gpui::StyledText::new(SharedString::from(phrase)).with_highlights(marks)),
        )
        .children(peer.map(|peer| div().flex_1().min_w_0().flex().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).child(peer)))
        .children(agent.map(|agent| agent_mark(look, key, &agent)))
        .child(time)
        .children(stop);
    let second = working_on.map(|line| {
        div()
            .pl(side + gap)
            .min_w_0()
            .truncate()
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_2XS) + gpui::px(0.5))
            .line_height(look.length(token::LEADING_2XS))
            .text_color(look.color(token::FG_SUBTLE))
            .child(line)
    });
    let note = note.map(|line| {
        div()
            .pl(side + gap)
            .min_w_0()
            .truncate()
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_SUBTLE))
            .child(line)
    });
    let below = below.map(|below| div().pl(side + gap).pt(look.length(token::SPACE_1)).min_w_0().child(below));
    labelled(
        div()
            .id(SharedString::from(format!("call:{key}")))
            .flex()
            .min_w_0()
            .child(rail)
            .child(div().flex_1().min_w_0().flex().flex_col().pl(look.length(token::SPACE_3)).pr(look.length(token::SPACE_2)).py(look.length(token::SPACE_1)).child(first).children(second).children(note).children(below)),
        Role::Row,
        said,
    )
    .into_any_element()
}

impl JobView {
    /// The mark of a Check run and the word it says.
    pub(super) fn check_mark(&self, state: SessionCheckState, look: &Look) -> AnyElement {
        let (icon, ink, word) = check_look(state);
        div()
            .id(SharedString::from(format!("check-mark:{word}")))
            .flex_none()
            .flex()
            .justify_center()
            .w(look.length(token::SPACE_4))
            .child(glyph(look, icon, Size::Small, look.color(ink)))
            .tooltip(tip(word))
            .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn checks(
        &self,
        ix: usize,
        id: &str,
        rows: &[SessionRow],
        page: &Page,
        look: &Look,
        now: DateTime<Local>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let item = self.checks_item(ix, id, rows, page, look, now, cx);
        let Some(SessionRow::Check { name, target, state, at, run, .. }) = rows.iter().rev().find(|row| matches!(row, SessionRow::Check { .. })) else { return item };
        let spot = self.spot(page, &format!("check-item:{id}"), cx);
        let (_, _, word) = check_look(*state);
        let text = [name.as_str(), target.as_deref().unwrap_or(""), word].join(" ").split_whitespace().collect::<Vec<_>>().join(" ");
        let wrap = div().id(SharedString::from(format!("check-item:{id}"))).track_focus(&spot.focus).child(item);
        // A lone run opens its run on a press, as Electron's does; Enter and Space reach it through the click.
        let lone = rows.iter().filter(|row| matches!(row, SessionRow::Check { .. })).count() == 1;
        let wrap = if lone {
            let (open, run) = (name.clone(), *run);
            wrap.cursor_pointer()
                .rounded(look.length(token::RADIUS_SM))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
                .on_click(cx.listener(move |this, _, window, cx| this.open_check(open.clone(), run, window, cx)))
        } else {
            wrap
        };
        let menu = self.menu_on(wrap, &spot, "Check", spot.focus.clone(), Rc::new(teach_entries), self.teach_pick("check", text, Some(at.clone())), cx);
        if !lone {
            return menu.into_any_element();
        }
        let said = match target {
            Some(target) => format!("Check {name} {target}, {word}"),
            None => format!("Check {name}, {word}"),
        };
        labelled(menu, Role::Button, said).into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn checks_item(
        &self,
        ix: usize,
        id: &str,
        rows: &[SessionRow],
        page: &Page,
        look: &Look,
        now: DateTime<Local>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let runs: Vec<(&String, SessionCheckState, Option<&String>, &ipc::Instant)> = rows
            .iter()
            .filter_map(|row| match row {
                SessionRow::Check { name, state, target, at, .. } => Some((name, *state, target.as_ref(), at)),
                _ => None,
            })
            .collect();
        let Some(&(name, state, target, _)) = runs.last() else { return div().into_any_element() };
        let (_, _, word) = check_look(state);
        let target_line = |target: Option<&String>| {
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_family(mono(look))
                .text_color(look.color(token::FG_SUBTLE))
                .child(target.cloned().unwrap_or_default())
        };
        if runs.len() == 1 {
            return div()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .min_w_0()
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .child(self.check_mark(state, look))
                .child(div().flex_none().text_color(look.color(token::FG_MUTED)).child(name.clone()))
                .child(target_line(target))
                .into_any_element();
        }
        let key = format!("checks:{id}");
        let head = vec![chevron(look, page.opened.contains(&key)), self.check_mark(state, look), div().child(name.clone()).into_any_element()];
        let body = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1))
            .children(runs.iter().map(|&(_, state, target, at)| {
                div()
                    .flex()
                    .items_center()
                    .gap(look.length(token::SPACE_2))
                    .child(self.check_mark(state, look))
                    .child(target_line(target))
                    .child(self.stamp(at, look, now, true, cx))
            }))
            .into_any_element();
        self.fold(ix, key, format!("Check {name}, latest {word}"), head, Some(body), page, look, cx)
    }

    /// A run of calls as one card (take A, approved 26 Nov). Live: the newest thought as the headline, a strip of
    /// one tile per call, and the running call in a box under it. Done: the strip, the run's words and its time on one
    /// line. A press opens either on the thoughts and calls in order.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn calls(
        &self,
        ix: usize,
        id: &str,
        rows: &[SessionRow],
        live: bool,
        end: Option<&ipc::Instant>,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let texts: Vec<String> = rows
            .iter()
            .map(|row| match row {
                SessionRow::Tool { text, .. } => text.clone(),
                SessionRow::Ask { ask, .. } => format!("{} {}", ask.tool, ask.detail),
                _ => String::new(),
            })
            .collect();
        let refs: Vec<&str> = texts.iter().map(String::as_str).filter(|text| !text.is_empty()).collect();
        let label = format!("Tool calls: {}", calls::names_of(&refs).join(", "));
        let job = self.shown.clone().unwrap_or_default();
        let key = format!("calls:{id}");
        let open = page.opened.contains(&key);
        // A thought last in a live run means no call runs: the agent is thinking.
        let thinking = live && matches!(rows.last(), Some(SessionRow::Reasoning { .. }));
        let running_at = rows.iter().rposition(|row| !matches!(row, SessionRow::Reasoning { .. })).filter(|_| live && !thinking);
        let (latest, before) = latest_thoughts(rows);
        let now = running_now(&job).to_rfc3339();
        // Each call as the strip draws it: its kind, its phrase and the time it took (so far, while it runs).
        let seen: Vec<Seen> = rows
            .iter()
            .enumerate()
            .filter(|(_, row)| !matches!(row, SessionRow::Reasoning { .. }))
            .map(|(at, row)| {
                let running = running_at == Some(at);
                let ends = rows.get(at + 1).map(SessionRow::at).or(end);
                let time = if running { elapsed_words(row.at().as_str(), &now) } else { ends.and_then(|ends| elapsed_words(row.at().as_str(), ends.as_str())) };
                let (kind, phrase) = match row {
                    SessionRow::WindowAsk { question, .. } => (Kind::Other, question.clone()),
                    SessionRow::Tool { message: Some(message), .. } => (Kind::Message, format!("Message to {}", peer_name(message))),
                    // Fleet's own phrase for the call, where its input carried one; else the one made from its line.
                    SessionRow::Tool { description: Some(said), .. } if !said.trim().is_empty() => (calls::kind_of(&texts[at]), said.clone()),
                    _ => (calls::kind_of(&texts[at]), calls::call_line(&texts[at], running)),
                };
                Seen { at, kind, phrase, time: time.unwrap_or_default(), running }
            })
            .collect();
        // A tile names its call to a screen reader, and its phrase and time to a pointer.
        let mut tiles = Some(
            seen.iter()
                .map(|one| {
                    let name = SharedString::from(format!("call-tile:{id}:{}", one.at));
                    let said = if one.time.is_empty() { one.phrase.clone() } else { format!("{} \u{b7} {}", one.phrase, one.time) };
                    labelled(tile(look, one.kind, one.running).id(name.clone()).tooltip(tip(said)), Role::ListItem, one.phrase.clone()).into_any_element()
                })
                .collect::<Vec<AnyElement>>(),
        );
        if thinking {
            tiles.get_or_insert_with(Vec::new).push(thinking_tile(look, id));
        }
        let spot = self.spot(page, &key, cx);
        let toggled = key.clone();
        let first = rows.first().map(SessionRow::at);
        let head = if live {
            let headline_key = latest.map_or_else(|| format!("call:{id}:{}", running_at.unwrap_or(0)), |(thought, _)| thought.to_string());
            let said = headline_said(latest.map(|(_, text)| text), &seen);
            vec![
                headline(look, &headline_key, &said, latest.and(before).map(|(_, text)| text), thinking),
                div().flex_none().h(look.length(token::LEADING_SM)).flex().items_center().children(first.map(|at| timer(&job, &format!("run:{id}"), at, None, true, look))).into_any_element(),
                div().flex_none().h(look.length(token::LEADING_SM)).flex().items_center().child(chevron(look, open)).into_any_element(),
            ]
        } else {
            let total = first.and_then(|first| elapsed_words(first.as_str(), end.or(rows.last().map(SessionRow::at)).map_or("", ipc::Instant::as_str)));
            vec![
                div().flex().flex_none().items_center().gap(look.length(token::SPACE_1)).min_w_0().max_w(gpui::relative(0.6)).overflow_hidden().children(tiles.take().unwrap_or_default()).into_any_element(),
                div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_MUTED)).child(calls::calls_line(&refs, false)).into_any_element(),
                div()
                    .flex_none()
                    .font_family(mono(look))
                    .text_size(look.length(token::TEXT_2XS))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_SUBTLE))
                    .children(total)
                    .into_any_element(),
                div().flex_none().h(look.length(token::LEADING_SM)).flex().items_center().child(chevron(look, open)).into_any_element(),
            ]
        };
        let head = labelled(
            div()
                .id(SharedString::from(key.clone()))
                .track_focus(&spot.focus)
                .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
                .rounded(look.length(token::RADIUS_MD))
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .w_full()
                .min_w_0()
                .cursor_pointer()
                .children(head)
                .on_click(cx.listener(move |this, _, _, cx| this.toggle(ix, toggled.clone(), cx))),
            Role::Button,
            label.clone(),
        );
        let hue = look.color(token::STATUS_RUNNING);
        let mut shadows = look.shadows(token::SHADOW_CARD);
        if live {
            // The glow is approved for the live card alone (take A).
            shadows.push(BoxShadow { color: hue.opacity(0.08), offset: point(px(0.), px(0.)), blur_radius: look.length(token::SPACE_4), spread_radius: px(0.), inset: false });
        }
        let mut card = div()
            .id(SharedString::from(format!("calls-card:{id}")))
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2) + look.length(token::SPACE_1) * 0.5)
            .w_full()
            .min_w_0()
            .px(look.length(token::SPACE_3) + look.length(token::SPACE_1) * 0.5)
            .py(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG) + look.length(token::SPACE_1))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(if live { hue.opacity(0.45) } else { look.color(token::BORDER_SUBTLE) })
            .bg(look.color(token::BG_RAISED))
            .shadow(shadows)
            .child(head);
        if live {
            card = card.relative().child(crate::parts::ring::ring_overlay(look, SharedString::from(format!("calls-ring:{id}")), look.length(token::RADIUS_LG) + look.length(token::SPACE_1), hue));
            card = card.child(div().flex().flex_wrap().gap(look.length(token::SPACE_1)).min_h(look.length(token::SPACE_4) + look.length(token::SPACE_1)).children(tiles.take().unwrap_or_default()));
            // What runs past the line stands in the box while a call runs, else under the strip.
            let mut behind = self.background_section(&job, true, look, cx);
            // The box under the strip, while a call runs: what it works on, its count and Stop.
            if let Some(one) = seen.iter().find(|one| one.running) {
                let doing = calls::working_on(&texts[one.at]).unwrap_or_else(|| one.phrase.clone());
                let since = rows[one.at].at();
                // What the command has written lately, from the row's activity: Fleet reads it off the output file.
                let written = self.shown.as_deref().and_then(|job| self.record(job, cx)).and_then(|job| job.activity.as_ref()).map(|activity| tail_of(&activity.tails, rows[one.at].id())).unwrap_or_default();
                card = card.child(
                    labelled(
                        div()
                            .id(SharedString::from(format!("calls-running:{id}")))
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .pl(look.length(token::SPACE_2) + look.length(token::SPACE_1) * 0.5)
                            .pr(look.length(token::SPACE_1))
                            .py(look.length(token::SPACE_1))
                            .rounded(look.length(token::RADIUS_LG))
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(look.color(token::BORDER_SUBTLE))
                            .bg(look.color(token::BG_SUNKEN))
                            .font_family(mono(look))
                            .text_size(look.length(token::TEXT_2XS))
                            .line_height(look.length(token::LEADING_SM))
                            .child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(look.length(token::SPACE_2))
                                    .min_w_0()
                                    .child(div().flex_1().min_w_0().min_h(look.length(token::H_CONTROL_SM)).flex().items_center().text_color(look.color(token::FG_DEFAULT)).child(div().min_w_0().child(doing.clone())))
                                    .child(div().flex_none().h(look.length(token::H_CONTROL_SM)).flex().items_center().child(timer(&job, &format!("box:{id}"), since, None, true, look)))
                                    .child(self.stop_button(look, cx)),
                            )
                            .children(written.into_iter().enumerate().map(|(at, line)| {
                                div().id(SharedString::from(format!("calls-output:{id}:{at}"))).min_w_0().pr(look.length(token::SPACE_1)).truncate().text_color(look.color(token::FG_MUTED)).child(line)
                            }))
                            .children(behind.take()),
                        Role::Status,
                        doing,
                    ),
                );
            }
        }
        if open {
            card = card.child(self.calls_open(ix, id, rows, &texts, running_at, end, page, look, cx));
        }
        labelled(card, Role::Group, label).into_any_element()
    }

    /// An open run: each thought as a plain line above the calls that followed it, each call a compact row that keeps
    /// what a call has always done: focus, a press or Return that opens what it names, and Teach on a right press.
    #[allow(clippy::too_many_arguments)]
    fn calls_open(
        &self,
        ix: usize,
        id: &str,
        rows: &[SessionRow],
        texts: &[String],
        running_at: Option<usize>,
        end: Option<&ipc::Instant>,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let job = self.shown.clone().unwrap_or_default();
        // The Check run each shell call started, by the call's row id.
        let ran: HashMap<String, (String, u64)> = self
            .check_rows(&job, cx)
            .into_iter()
            .filter_map(|row| match row {
                SessionRow::Check { name, run, tool_row: Some(tool), .. } => Some((tool, (name, run))),
                _ => None,
            })
            .collect();
        let lines = rows.iter().enumerate().map(|(at, row)| {
            if let SessionRow::Reasoning { id: thought, text, .. } = row {
                return thought_line(thought, text, look);
            }
            let running = running_at == Some(at);
            let end = rows.get(at + 1).map(SessionRow::at).or(end);
            let one = match row {
                SessionRow::WindowAsk { question, .. } => Call::plain(Kind::Other, question.clone(), None),
                SessionRow::Tool { message: Some(message), .. } => self.message_call(&format!("tool-message:{id}:{at}"), message, page, look, cx),
                _ => Call {
                    // The picture a `Read` looked at, under its line; a press opens it full size.
                    below: match row {
                        SessionRow::Tool { image: Some(path), .. } => super::pictures::read_picture(path).and_then(|file| self.picture_tile(&file, look, cx)),
                        _ => None,
                    },
                    ..Call::plain(
                        calls::kind_of(&texts[at]),
                        // Fleet's own phrase for the call, where its input carried one; else the one made from its line.
                        match row {
                            SessionRow::Tool { description: Some(said), .. } if !said.trim().is_empty() => said.clone(),
                            _ => calls::call_line(&texts[at], running),
                        },
                        None,
                    )
                },
            };
            let one = match row {
                SessionRow::Tool { subagent: Some(subagent), .. } => Call { agent: subagent.agent_type.clone(), ..one },
                _ => one,
            };
            let marks = self.line_marks(&format!("call:{id}:{at}"), &one.phrase, look);
            let line = call_row(&job, &format!("{id}:{at}"), one, row.at(), if running { None } else { end }, running, marks, look);
            // A row opens what it names on a press or Return: a message's words under it, the Check run a call
            // started, the file a call read or wrote.
            let opens = match row {
                SessionRow::Tool { message: Some(_), .. } => Some(Opens::Words(format!("tool-message:{id}:{at}"))),
                SessionRow::Tool { id: tool, image: None, .. } => {
                    ran.get(tool).map(|(name, run)| Opens::Check(name.clone(), *run)).or_else(|| calls::file_of(&texts[at]).map(Opens::File))
                }
                _ => None,
            };
            if texts[at].is_empty() {
                return match opens {
                    Some(opened) => div()
                        .id(SharedString::from(format!("call-press:{id}:{at}")))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| this.open_call(ix, &opened, window, cx)))
                        .child(line)
                        .into_any_element(),
                    None => line,
                };
            }
            // Each call is a Command, as Electron's: it takes focus and a right press offers Teach.
            let key = format!("call-command:{id}:{at}");
            let spot = self.spot(page, &key, cx);
            let command = div()
                .id(SharedString::from(key))
                .track_focus(&spot.focus)
                .rounded(look.length(token::RADIUS_SM))
                .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
                .when_some(opens, |command, opened| {
                    let keyed = opened.clone();
                    command
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, window, cx| this.open_call(ix, &opened, window, cx)))
                        .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                            if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                                cx.stop_propagation();
                                this.open_call(ix, &keyed, window, cx);
                            }
                        }))
                })
                .child(line);
            self.menu_on(command, &spot, "Command", spot.focus.clone(), Rc::new(teach_entries), self.teach_pick("command", texts[at].clone(), Some(row.at().clone())), cx).into_any_element()
        });
        div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_1) * 0.5)
            .pt(look.length(token::SPACE_1))
            .border_t(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .children(lines)
            .into_any_element()
    }

    /// What a pressed call row opens.
    fn open_call(&mut self, ix: usize, opens: &Opens, window: &mut Window, cx: &mut Context<Self>) {
        match opens {
            Opens::Words(key) => self.toggle(ix, key.clone(), cx),
            // A call names no lines on the wire, so the file opens at its top.
            Opens::File(path) => self.open_file(path.clone(), window, cx),
            Opens::Check(name, run) => self.open_check_tab(name.clone(), *run, cx),
        }
    }

    /// A `SendMessage` call: "Message to" and the Job it went to by title, a link where Fleet placed it; the
    /// summary under it; the words it sent while the row is open.
    fn message_call(&self, key: &str, message: &ipc::ToolMessage, page: &Page, look: &Look, cx: &Context<Self>) -> Call {
        let to = &message.to;
        let name = to.title.clone().filter(|title| !title.trim().is_empty()).unwrap_or_else(|| to.name.clone());
        let peer = match to.session_id.as_ref() {
            Some(job) => {
                let job = job.as_str().to_string();
                labelled(
                    div()
                        .id(SharedString::from(format!("{key}:to")))
                        .min_w_0()
                        .truncate()
                        .cursor_pointer()
                        .text_color(look.color(token::ACCENT))
                        .hover(|style| style.underline())
                        .child(name.clone())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.open_job(job.clone(), cx);
                        })),
                    Role::Link,
                    name.clone(),
                )
                .into_any_element()
            }
            // A name Fleet could not place is drawn as written.
            None => div().min_w_0().truncate().font_family(mono(look)).text_color(look.color(token::FG_MUTED)).child(name.clone()).into_any_element(),
        };
        let below = page.opened.contains(key).then(|| {
            labelled(div()
                .id(SharedString::from(format!("{key}:text")))
                .flex()
                .flex_col()
                .p(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_MD))
                .bg(look.color(token::BG_SUNKEN))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_DEFAULT))
                .children(message.text.lines().map(|line| div().min_h(look.length(token::LEADING_SM)).child(line.to_string()))), Role::Group, format!("Sent to {name}"))
                .into_any_element()
        });
        Call { peer: Some((peer, name)), note: message_note(message), below, ..Call::plain(Kind::Message, "Message to".into(), None) }
    }

    /// The subagent an `Agent` call started, as a take A call row: running, the agent's moving icon, its
    /// brief, a counting time and its latest call on a second line; done, one grey line with the time it
    /// took. A press opens its own thread.
    pub(super) fn subagent(&self, id: &str, subagent: &ToolSubagent, look: &Look, cx: &Context<Self>) -> AnyElement {
        let task = subagent.task.clone();
        let word = match subagent.state {
            ToolSubagentState::Running => "running",
            ToolSubagentState::Finished => "finished",
            ToolSubagentState::CutOff => "cut off",
        };
        self.subagent_line(&format!("subagent:{id}"), subagent, format!("Subagent {task}, {word}"), look, cx)
    }

    /// One subagent's take A row, pressed to open its thread, labelled `said`. The thread's row and the
    /// card at the foot both draw it.
    pub(super) fn subagent_line(&self, key: &str, subagent: &ToolSubagent, said: String, look: &Look, cx: &Context<Self>) -> AnyElement {
        let running = subagent.state == ToolSubagentState::Running;
        let one = Call { agent: subagent.agent_type.clone(), ..Call::plain(Kind::Agent, subagent.task.clone(), subagent.latest.clone().filter(|_| running)) };
        let state = match subagent.state {
            ToolSubagentState::Running => "Subagent running",
            ToolSubagentState::Finished => "Subagent finished",
            ToolSubagentState::CutOff => "Subagent cut off",
        };
        let tooltip = match &subagent.agent_type {
            Some(kind) => format!("{state} \u{b7} {kind}"),
            None => state.to_string(),
        };
        // A cut-off one is marked as the registry's stopped state, so it never reads as finished.
        let cut = (subagent.state == ToolSubagentState::CutOff).then(|| {
            div().id(SharedString::from(format!("{key}:cut"))).flex_none().child(glyph(look, "power", Size::Small, look.color(token::STATUS_KILLED))).tooltip(tip("Cut off")).into_any_element()
        });
        let opens = subagent.clone();
        labelled(
            div()
                .id(SharedString::from(key.to_string()))
                .cursor_pointer()
                .rounded(look.length(token::RADIUS_SM))
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip(tooltip))
                .on_click(cx.listener(move |this, _, window, cx| this.read_subagent(opens.clone(), window, cx)))
                .child(tool_row(self.shown.as_deref().unwrap_or_default(), key, one, &subagent.since, subagent.ended.as_ref(), running, cut, Vec::new(), look)),
            Role::Button,
            said,
        )
        .into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn fleet_turn(
        &self,
        ix: usize,
        id: &str,
        notice: &SessionRow,
        rows: &[SessionRow],
        handled: bool,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let SessionRow::Message { text, at, notice: word, .. } = notice else { return div().into_any_element() };
        let fold_key = format!("fleet-turn-fold:{id}");
        let mut head = vec![
            chevron(look, page.opened.contains(&fold_key)),
            div()
                .id(SharedString::from(format!("fleet-mark:{id}")))
                .child(glyph(look, "bell-ring", Size::Large, look.color(token::FG_SUBTLE)))
                .tooltip(tip("Fleet notice"))
                .into_any_element(),
            // The whole notice is the label's tooltip, as Electron's.
            labelled(
                div().id(SharedString::from(format!("fleet-label:{id}"))).min_w_0().truncate().child(summary_of(text)).tooltip(tip(text.clone())),
                Role::Label,
                summary_of(text),
            )
            .into_any_element(),
        ];
        if handled {
            head.push(
                div()
                    .id(SharedString::from(format!("fleet-handled:{id}")))
                    .child(glyph(look, "check", Size::Large, look.color(token::FG_SUBTLE)))
                    .tooltip(tip("Handled"))
                    .into_any_element(),
            );
        }
        let part = |key: String, text: String| {
            let marks = self.line_marks(&key, &text, look);
            div()
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_MUTED))
                .child(gpui::StyledText::new(SharedString::from(text)).with_highlights(marks))
        };
        let body = div()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .ml(look.length(token::SPACE_1))
            .pl(look.length(token::SPACE_4))
            .border_l(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_SUBTLE))
            .child(part(format!("fleet-notice:{id}"), text.clone()))
            .children(rows.iter().enumerate().map(|(at, row)| match row {
                SessionRow::Tool { text, .. } => part(format!("fleet-call:{id}:{at}"), text.clone()).into_any_element(),
                SessionRow::Message { id, text, .. } => self.prose(format!("fleet:{id}"), text, look, cx),
                _ => div().into_any_element(),
            }))
            .into_any_element();
        let spot = self.spot(page, &format!("fleet-turn:{id}"), cx);
        let back = self.spot(page, &fold_key, cx).focus;
        let said = page.cards.said.get(&format!("notice:{id}")).cloned();
        let word = word.clone();
        let entries_of = word.clone();
        let region = div()
            .id(SharedString::from(format!("fleet-turn:{id}")))
            .text_color(look.color(token::FG_SUBTLE))
            .child(self.fold(ix, fold_key, "Fleet turn".into(), head, Some(body), page, look, cx))
            .children(said.map(|why| refusal(look, &format!("notice:{id}"), why)));
        let region = self.menu_on(
            region,
            &spot,
            "Fleet notice",
            back,
            Rc::new(move || notice_entries(entries_of.as_deref())),
            self.notice_pick(&format!("notice:{id}"), text.clone(), Some(at.clone()), word),
            cx,
        );
        labelled(region, Role::Region, "Fleet turn").into_any_element()
    }
}

/// The second line of a `SendMessage` row: its summary, else the first line of the words it sent.
fn message_note(message: &ipc::ToolMessage) -> Option<String> {
    let said = |line: &str| (!line.trim().is_empty()).then(|| line.to_string());
    message.summary.as_deref().and_then(said).or_else(|| message.text.lines().find_map(said))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sent(summary: Option<&str>, text: &str) -> ipc::ToolMessage {
        ipc::ToolMessage { to: ipc::MessagePeer { name: "s-1a2b3c4d".into(), session_id: None, title: None }, summary: summary.map(str::to_string), text: text.into() }
    }

    #[test]
    fn a_sent_message_notes_its_summary_else_the_first_line_of_its_words_else_nothing() {
        assert_eq!(message_note(&sent(Some("Rebase done"), "Rebased on main.\nAll green.")).as_deref(), Some("Rebase done"));
        assert_eq!(message_note(&sent(None, "\n  \nRebased on main.\nAll green.")).as_deref(), Some("Rebased on main."));
        assert_eq!(message_note(&sent(Some("  "), "Rebased on main.")).as_deref(), Some("Rebased on main."));
        assert_eq!(message_note(&sent(None, "")), None);
        assert_eq!(message_note(&sent(Some(""), " \n ")), None);
    }

    #[test]
    fn a_notice_is_summed_up_by_its_first_sentence() {
        assert_eq!(summary_of("Your checks failed. Look at the log.\nMore"), "Your checks failed");
        assert_eq!(summary_of("One line."), "One line");
    }

    fn thought(id: &str, text: &str) -> SessionRow {
        SessionRow::Reasoning { id: id.into(), at: ipc::Instant::carried("2026-11-26T10:00:00Z"), text: text.into() }
    }

    fn call(id: &str, text: &str) -> SessionRow {
        SessionRow::Tool { id: id.into(), at: ipc::Instant::carried("2026-11-26T10:00:01Z"), text: text.into(), description: None, subagent: None, image: None, message: None }
    }

    fn seen_call(phrase: &str, running: bool) -> Seen {
        Seen { at: 0, kind: Kind::Run, phrase: phrase.into(), time: String::new(), running }
    }

    #[test]
    fn the_newer_of_two_thoughts_heads_the_run_and_the_older_slides_out() {
        let rows = [thought("r1", "first"), call("t1", "Read a.rs"), thought("r2", "second"), call("t2", "Read b.rs")];
        assert_eq!(latest_thoughts(&rows), (Some(("r2", "second")), Some(("r1", "first"))));
    }

    #[test]
    fn a_thought_before_the_calls_still_counts_and_a_run_with_none_has_none() {
        let rows = [thought("r1", "Looking at the router"), call("t1", "Read a.rs"), call("t2", "Grep b")];
        assert_eq!(latest_thoughts(&rows), (Some(("r1", "Looking at the router")), None));
        assert_eq!(latest_thoughts(&[call("t1", "Read a.rs")]), (None, None));
    }

    #[test]
    fn the_headline_is_the_newest_thought_else_the_running_calls_phrase_else_the_last() {
        let seen = [seen_call("Read a.rs", false), seen_call("Running cargo check", true), seen_call("Edited b.rs", false)];
        assert_eq!(headline_said(Some("Weighing two options"), &seen), "Weighing two options");
        assert_eq!(headline_said(None, &seen), "Running cargo check");
        assert_eq!(headline_said(None, &seen[..1]), "Read a.rs");
        assert_eq!(headline_said(None, &[]), "");
    }

    #[test]
    fn a_running_box_holds_the_lines_of_its_own_call_and_none_for_another() {
        let tails = vec![
            ipc::TaskTail { call: "toolu_1".into(), lines: vec!["Compiling a".into(), "Compiling b".into()] },
            ipc::TaskTail { call: "toolu_2".into(), lines: vec!["other".into()] },
        ];
        assert_eq!(tail_of(&tails, "toolu_1"), ["Compiling a", "Compiling b"]);
        assert!(tail_of(&tails, "toolu_3").is_empty());
        assert!(tail_of(&[], "toolu_1").is_empty());
    }
}
