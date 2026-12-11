//! The card a pull request's or an issue's row opens when the pointer rests on it: its number and title, where it
//! stands in chips, what else is known of it as named facts, and the start of its description. The lists' rows are one
//! line; this is where the rest is. Each tab says what its card holds (`Card`); this draws it.

use chrono::Local;
use gpui::{div, prelude::*, App, Context, FontFeatures, FontWeight, Role, SharedString, Window};
use std::sync::Arc;

use super::rows::{age, glyph, Size};
use crate::labels::labelled;
use crate::look::{token, ActiveLook, Token};
use crate::titlebar::parts::card as popover;

/// A state, a verdict or a label as a filled chip: a registry glyph where it has one, and a word.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Chip {
    pub icon: Option<&'static str>,
    pub word: String,
    pub hue: Token,
}

impl Chip {
    pub(super) fn new(icon: &'static str, word: impl Into<String>, hue: Token) -> Self {
        Self { icon: Some(icon), word: word.into(), hue }
    }

    pub(super) fn plain(word: impl Into<String>, hue: Token) -> Self {
        Self { icon: None, word: word.into(), hue }
    }
}

/// One named fact: its name in a column, then its words, with a glyph in a hue where the fact is a state.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Fact {
    pub name: &'static str,
    pub icon: Option<(&'static str, Token)>,
    pub said: String,
    /// Said after the words, muted: a Job's state beside its title.
    pub tail: Option<String>,
    pub mono: bool,
}

impl Fact {
    pub(super) fn new(name: &'static str, said: impl Into<String>) -> Self {
        Self { name, icon: None, said: said.into(), tail: None, mono: false }
    }

    pub(super) fn icon(mut self, icon: &'static str, hue: Token) -> Self {
        self.icon = Some((icon, hue));
        self
    }

    pub(super) fn mono(mut self) -> Self {
        self.mono = true;
        self
    }

    pub(super) fn tail(mut self, tail: impl Into<String>) -> Self {
        self.tail = Some(tail.into());
        self
    }
}

/// The Job that holds a row, with its mark: the glyph and hue its state has in the Jobs list.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct JobRef {
    pub title: String,
    pub icon: &'static str,
    pub hue: Token,
    pub said: String,
}

pub(super) fn job_ref(job: &ipc::SessionRecord) -> JobRef {
    let title = job.title.clone().unwrap_or_else(|| job.id.as_str().to_string());
    match crate::jobs::mark_of(job) {
        Some(mark) => {
            let (icon, said) = crate::jobs::glyph_of(mark.state, None);
            JobRef { title, icon, hue: crate::jobs::hue_of(mark.state), said: said.to_string() }
        }
        None => JobRef { title, icon: "circle-dashed", hue: token::FG_MUTED, said: String::new() },
    }
}

impl JobRef {
    pub(super) fn fact(&self) -> Fact {
        let fact = Fact::new("Job", self.title.clone()).icon(self.icon, self.hue);
        if self.said.is_empty() {
            fact
        } else {
            fact.tail(self.said.clone())
        }
    }
}

/// What the Pull requests and Issues tabs read of a row from its page or its tracker, once it has been read: not on the
/// Job's record, so held by the pane for the rows the pointer has rested on.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Read {
    pub author: Option<String>,
    /// When it was opened, RFC 3339.
    pub at: Option<String>,
    pub review: Option<ipc::PullRequestReviewState>,
    pub labels: Vec<String>,
    pub assignees: Vec<String>,
    pub body: Option<String>,
}

impl Read {
    pub(super) fn of_page(page: &ipc::PullRequestPage) -> Self {
        Self {
            author: page.author.clone().filter(|author| !author.is_empty()),
            at: page.created_at.clone(),
            review: Some(page.review),
            labels: Vec::new(),
            assignees: Vec::new(),
            body: page.body.clone(),
        }
    }

    pub(super) fn of_issue(read: &ipc::IssueRead) -> Self {
        Self {
            author: Some(read.author.clone()).filter(|author| !author.is_empty()),
            at: Some(read.opened_at.as_str().to_string()),
            review: None,
            labels: read.labels.clone(),
            assignees: read.assignees.clone(),
            body: Some(read.body.clone()),
        }
    }

    /// Who opened it and how long ago: `ada, 3d ago`, or either alone.
    pub(super) fn opened(&self) -> Option<String> {
        let when = self.at.as_deref().and_then(|at| age(at, Local::now()));
        match (self.author.as_deref(), when) {
            (Some(author), Some(when)) => Some(format!("{author}, {when}")),
            (Some(only), None) => Some(only.to_string()),
            (None, Some(only)) => Some(only),
            (None, None) => None,
        }
    }
}

/// The start of a description: its first lines, as plain words, a few of them and no more than a short card holds.
pub(super) fn start_of(body: &str) -> Option<String> {
    let lines: Vec<String> = body
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with("```") && !line.starts_with("<!--"))
        .map(crate::job_parts::words::plain_of)
        .filter(|line| !line.is_empty())
        .take(4)
        .collect();
    let said = lines.join("\n");
    let short: String = said.chars().take(360).collect();
    Some(short).filter(|short| !short.is_empty())
}

/// One card.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Card {
    /// `Pull request` or `Issue`, with the registry glyph and hue of the kind.
    pub kind: &'static str,
    pub icon: &'static str,
    pub hue: Token,
    pub number: String,
    pub title: String,
    pub chips: Vec<Chip>,
    pub facts: Vec<Fact>,
    pub body: Option<String>,
}

impl Card {
    /// The builder `hoverable_tooltip` takes: a view of its own, so the pointer can move onto it and it stays.
    pub(super) fn tip(self, live: Option<super::side_list::Live>) -> impl Fn(&mut Window, &mut App) -> gpui::AnyView + 'static {
        move |_, cx| {
            let card = live.as_ref().and_then(|live| live(cx)).unwrap_or_else(|| self.clone());
            cx.new(|_| CardView { card }).into()
        }
    }

    /// What VoiceOver reads it as, and what a walk finds it by.
    pub(super) fn name(&self) -> String {
        format!("{} {} {}", self.kind, self.number, self.title)
    }
}

struct CardView {
    card: Card,
}

impl Render for CardView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = cx.look().clone();
        let card = &self.card;
        let muted = look.color(token::FG_MUTED);
        let small = || div().text_size(look.length(token::TEXT_2XS)).line_height(look.length(token::LEADING_2XS));
        let figures = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
        let chip = |(at, one): (usize, &Chip)| {
            let ink = look.color(one.hue);
            let chip = div()
                .id(SharedString::from(format!("side-card-chip:{at}")))
                .flex_none()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .h(look.length(token::H_BADGE))
                .px(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_SM))
                .bg(ink.opacity(0.14))
                .text_size(look.length(token::TEXT_2XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(ink)
                .children(one.icon.map(|icon| glyph(&look, icon, Size::Small, ink)))
                .child(SharedString::from(one.word.clone()));
            labelled(chip, Role::Image, one.word.clone()).into_any_element()
        };
        let fact = |(at, one): (usize, &Fact)| {
            let said = match &one.tail {
                Some(tail) => format!("{}: {}, {tail}", one.name, one.said),
                None => format!("{}: {}", one.name, one.said),
            };
            let row = small()
                .id(SharedString::from(format!("side-card-fact:{at}")))
                .flex()
                .items_start()
                .gap(look.length(token::SPACE_3))
                .child(div().flex_none().w(look.length(token::H_CONTROL) * 2.).text_color(muted).child(one.name))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_start()
                        .gap(look.length(token::SPACE_1))
                        .text_color(look.color(token::FG_DEFAULT))
                        .children(one.icon.map(|(icon, hue)| glyph(&look, icon, Size::Small, look.color(hue))))
                        .child(
                            div()
                                .min_w_0()
                                .when(one.mono, |said| said.font_family(look.font_stack(token::FONT_MONO).into_iter().next().unwrap_or_default()))
                                .child(SharedString::from(one.said.clone())),
                        )
                        .children(one.tail.clone().map(|tail| div().flex_none().text_color(muted).child(SharedString::from(tail)))),
                );
            labelled(row, Role::Group, said).into_any_element()
        };
        let name = card.name();
        let body = div()
            .id("side-card")
            .w(look.length(token::W_TOOLTIP))
            .child(
                popover(&look)
                    .gap(look.length(token::SPACE_2))
                    .p(look.length(token::SPACE_3))
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .child(
                        small()
                            .flex()
                            .items_center()
                            .gap(look.length(token::SPACE_1))
                            .text_color(muted)
                            .child(glyph(&look, card.icon, Size::Small, look.color(card.hue)))
                            .child(card.kind)
                            .child(div().font_features(figures).text_color(look.color(token::FG_SUBTLE)).child(SharedString::from(card.number.clone()))),
                    )
                    .child(
                        div()
                            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                            .text_size(look.length(token::TEXT_SM))
                            .line_height(look.length(token::LEADING_SM))
                            .child(SharedString::from(card.title.clone())),
                    )
                    .when(!card.chips.is_empty(), |parts| parts.child(div().flex().flex_wrap().gap(look.length(token::SPACE_1)).children(card.chips.iter().enumerate().map(chip))))
                    .when(!card.facts.is_empty(), |parts| parts.child(div().flex().flex_col().gap(look.length(token::SPACE_1)).children(card.facts.iter().enumerate().map(fact))))
                    .children(card.body.clone().map(|body| {
                        small()
                            .pt(look.length(token::SPACE_2))
                            .border_t(look.length(token::BORDER_WIDTH))
                            .border_color(look.color(token::BORDER_SUBTLE))
                            .text_color(muted)
                            .line_clamp(4)
                            .child(SharedString::from(body))
                    })),
            );
        labelled(body, Role::Tooltip, name)
    }
}

/// How long a read stands before the next rest of the pointer asks again.
const STALE: std::time::Duration = std::time::Duration::from_secs(30);

impl super::JobView {
    /// What the pane read of a pull request or an issue, by its key.
    pub(super) fn card_read(&self, key: &str) -> Option<Read> {
        self.panes.card_reads.get(key).and_then(|(_, read)| read.clone())
    }

    /// Whether `key` wants asking: not asked within `STALE`. Asking is marked at once, so a pointer that goes off and on
    /// does not ask twice.
    fn card_wanted(&mut self, key: &str) -> bool {
        let held = self.panes.card_reads.get(key);
        if held.is_some_and(|(at, _)| at.elapsed() < STALE) {
            return false;
        }
        let kept = held.and_then(|(_, read)| read.clone());
        self.panes.card_reads.insert(key.to_string(), (std::time::Instant::now(), kept));
        true
    }

    fn card_held(&mut self, key: String, read: Option<Read>, cx: &mut gpui::Context<Self>) {
        let kept = read.or_else(|| self.card_read(&key));
        self.panes.card_reads.insert(key, (std::time::Instant::now(), kept));
        cx.notify();
    }

    /// The pointer came onto a pull request's row: its page is read for who opened it, when, and its review.
    pub(super) fn card_of_pull(&mut self, pull: &super::pulls::Pull, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manifest) = pull.manifest.clone() else { return };
        let (key, number) = (card_key_pull(&manifest, pull.number), pull.number);
        if !self.card_wanted(&key) {
            return;
        }
        if self.fleet.is_none() {
            let page = crate::data_source::get().pull_page(&format!("{manifest}#{number}"));
            self.card_held(key, page.as_ref().map(Read::of_page), cx);
            return;
        }
        let path = format!("/pull_request_details/{}/{number}", super::wire::encoded(&manifest));
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.ok().and_then(|bytes| ipc::decode::<ipc::PullRequestPage>("PullRequestPage", &bytes).ok());
                this.card_held(key.clone(), read.as_ref().map(Read::of_page), cx);
            }),
        );
    }

    /// The pointer came onto an issue's row: the tracker is read for who opened it, its labels and who has it.
    pub(super) fn card_of_issue(&mut self, item: &super::issues::IssueItem, window: &mut Window, cx: &mut Context<Self>) {
        let Some(manifest) = item.manifest.clone() else { return };
        let key = card_key_issue(item);
        if !self.card_wanted(&key) {
            return;
        }
        if self.fleet.is_none() {
            let read = crate::data_source::get().issue(&item.key());
            self.card_held(key, read.as_ref().map(Read::of_issue), cx);
            return;
        }
        let path = format!("/issues/{}/{}", super::wire::encoded(manifest.as_str()), super::wire::encoded(&item.reference));
        self.get(
            path,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.ok().and_then(|bytes| ipc::decode::<ipc::IssueRead>("IssueRead", &bytes).ok());
                this.card_held(key.clone(), read.as_ref().map(Read::of_issue), cx);
            }),
        );
    }
}

pub(super) fn card_key_pull(manifest: &str, number: u64) -> String {
    format!("pr:{manifest}#{number}")
}

pub(super) fn card_key_issue(item: &super::issues::IssueItem) -> String {
    format!("issue:{}", item.key())
}
