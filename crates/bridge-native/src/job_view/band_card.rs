//! The card in the thread for a page and a draft, in the Band look the owner approved on 14 Nov 2026: a header
//! band filled with where the artifact stands, its first screen in a sunken well cropped at 240, and the acts in a
//! footer. The sketch card (`sketch_card.rs`) is the reference for the look; what the acts do is each card's own,
//! passed in as one handler so a page and a draft share the frame and the keys and differ in what they send.

use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, Context, FontWeight, Role, SharedString, Window};
use ipc::{AnswerDocument, ArtifactBy, ArtifactFor, ArtifactForm, ArtifactRef, ArtifactState, DismissWaiting, DocumentHow, SessionId, ThreadDocument};

use super::acts::{refusal, Answer, Mode};
use super::artifacts_tab::{Picture, PictureKey};
use super::cards::{quote, settled_of, Said};
use super::rows::{mono, tip};
use super::sketch_card::{act, mixed, Kind};
use super::{JobView, Page};
use crate::assets::icon_path;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// Where an artifact stands: the colour of its band and the word on its chip.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Stand {
    Asking,
    Approved,
    SentBack,
    Reading,
    Withdrawn,
    Dismissed,
}

impl Stand {
    pub(super) fn of(state: ArtifactState) -> Self {
        match state {
            ArtifactState::Asking => Stand::Asking,
            ArtifactState::Approved => Stand::Approved,
            ArtifactState::SentBack => Stand::SentBack,
            ArtifactState::Reading => Stand::Reading,
            ArtifactState::Withdrawn => Stand::Withdrawn,
            ArtifactState::Dismissed => Stand::Dismissed,
        }
    }

    pub(super) fn word(self) -> &'static str {
        match self {
            Stand::Asking => "Asking",
            Stand::Approved => "Approved",
            Stand::SentBack => "Sent back",
            Stand::Reading => "Reading",
            Stand::Withdrawn => "Withdrawn",
            Stand::Dismissed => "Dismissed",
        }
    }

    pub(super) fn ink(self) -> Token {
        match self {
            Stand::Asking => token::STATUS_AWAITING_REVIEW,
            Stand::Approved => token::STATUS_COMPLETED_SUCCESS,
            Stand::SentBack => token::STATUS_REJECTED,
            Stand::Reading => token::STATUS_NOT_STARTED,
            Stand::Withdrawn | Stand::Dismissed => token::STATUS_KILLED,
        }
    }

    pub(super) fn tip(self) -> &'static str {
        match self {
            Stand::Asking => "Waiting on your answer",
            Stand::Approved => "You approved it",
            Stand::SentBack => "You sent it back with changes",
            Stand::Reading => "Shown to you, with no answer asked",
            Stand::Withdrawn => "The Job took it back",
            Stand::Dismissed => "You passed on it",
        }
    }
}

/// The kind's glyph and its colour: a sketch is a step's, a draft a setup's, a page a gate's.
pub(super) fn kind_look(form: ArtifactForm) -> (&'static str, Token, &'static str) {
    match form {
        ArtifactForm::Sketch => ("layers", token::KIND_STEP, "Sketch"),
        ArtifactForm::Draft => ("file-text", token::KIND_SETUP, "Draft"),
        ArtifactForm::Page => ("scroll-text", token::KIND_GATE, "Page"),
    }
}

/// The 26 px tile that carries the kind's glyph.
pub(super) fn tile(look: &Look, form: ArtifactForm) -> gpui::Div {
    let (glyph, ink, _) = kind_look(form);
    glyph_tile(look, glyph, ink)
}

/// The 26 px tile that carries `glyph` in `ink`, for a kind `kind_look` does not name.
pub(super) fn glyph_tile(look: &Look, glyph: &str, ink: Token) -> gpui::Div {
    let ink = look.color(ink);
    div()
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .size(look.length(token::SPACE_6) + look.length(token::BORDER_WIDTH) * 2.)
        .rounded(look.length(token::RADIUS_MD))
        .bg(ink.opacity(0.18))
        .child(gpui::svg().path(icon_path(glyph)).flex_none().size(look.length(token::TEXT_BASE)).text_color(ink))
}

/// The state chip: a dot and its word, in the state's colour. `words`, where Fleet gave any, is its tooltip.
pub(super) fn state_chip(look: &Look, id: String, stand: Stand, words: Option<&str>, named: Option<&str>) -> AnyElement {
    let said = words.map(|words| words.to_string()).unwrap_or_else(|| stand.tip().to_string());
    dot_chip(look, id, stand.ink(), stand.word(), said, named.unwrap_or(stand.word()))
}

/// A state chip of any state: a dot and `word` in `ink`, `said` in its tooltip, `named` for VoiceOver.
pub(super) fn dot_chip(look: &Look, id: String, ink: Token, word: &'static str, said: String, named: &str) -> AnyElement {
    let ink = look.color(ink);
    let said: SharedString = said.into();
    labelled(
        div()
            .id(SharedString::from(id))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .rounded_full()
            .bg(ink.opacity(0.16))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(ink)
            .tooltip(tip(said))
            .child(gpui::svg().path(icon_path("circle-dot")).flex_none().size(look.length(token::TEXT_2XS)).text_color(ink))
            .child(word),
        Role::Status,
        named.to_string(),
    )
    .into_any_element()
}

/// The revision chip: `r3` in mono, who made it and when in its tooltip.
pub(super) fn revision_chip(look: &Look, id: String, number: u32, said: String) -> AnyElement {
    labelled(
        div()
            .id(SharedString::from(id))
            .flex_none()
            .px(look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) * 2.)
            .rounded(look.length(token::RADIUS_SM))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .font_family(mono(look))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .text_color(look.color(token::FG_MUTED))
            .tooltip(tip(said))
            .child(format!("r{number}")),
        Role::Label,
        format!("Revision {number}"),
    )
    .into_any_element()
}

/// The pill that says the newest revision is his, in his colour, with the revision it names in its tooltip.
pub(super) fn yours_pill(look: &Look, id: String, said: String) -> AnyElement {
    let ink = look.color(token::YOU);
    labelled(
        div()
            .id(SharedString::from(id))
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .rounded_full()
            .bg(ink.opacity(0.16))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(ink)
            .tooltip(tip(said))
            .child(gpui::svg().path(icon_path("pencil")).flex_none().size(look.length(token::TEXT_2XS)).text_color(ink))
            .child("Your edit"),
        Role::Label,
        "Your edit",
    )
    .into_any_element()
}

/// What the header draws.
pub(super) struct Head<'a> {
    pub key: &'a str,
    pub title: &'a str,
    pub form: ArtifactForm,
    pub stand: Stand,
    pub words: Option<&'a str>,
    /// The newest revision's number and what its tooltip says.
    pub revision: Option<(u32, String)>,
    /// The newest revision is his: what the pill's tooltip says.
    pub yours: Option<String>,
    pub for_line: Option<&'a ArtifactFor>,
    /// What the chip is named for VoiceOver where its word is not the whole of it: `Approved with your fixes`.
    pub named: Option<&'a str>,
}

/// The For line's sentence, trimmed. A line of links alone has none, and draws nothing: its links are the reader's.
pub(super) fn for_sentence(line: Option<&ArtifactFor>) -> Option<&str> {
    line.and_then(|line| line.text.as_deref()).map(str::trim).filter(|text| !text.is_empty())
}

/// What the For line's tooltip and VoiceOver read: the whole sentence.
fn for_tip(text: &str) -> String {
    format!("For: {text}")
}

/// The For line: `For:` and the sentence on one line, cut with an ellipsis, or wrapped whole once pressed. A press again
/// folds it. `id` is the element's and the key its fold is kept under.
pub(super) fn for_line(look: &Look, id: String, text: &str, open: bool, cx: &Context<JobView>) -> AnyElement {
    let said = for_tip(text);
    let key = id.clone();
    labelled(
        div()
            .id(SharedString::from(id))
            .flex()
            .min_w_0()
            .gap(look.length(token::SPACE_1))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .when(!open, |line| line.tooltip(tip(said.clone())))
            .child(div().flex_none().font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_DEFAULT)).child("For:"))
            .child(div().flex_1().min_w_0().when(!open, |words| words.truncate()).child(SharedString::from(text.to_string())))
            // The line sits inside a card a press opens: this press is the line's alone.
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.fold_for(&key, cx);
            })),
        Role::Button,
        said,
    )
    .into_any_element()
}

impl JobView {
    /// Whether the For line kept under `key` is unfolded.
    pub(super) fn for_unfolded(&self, key: &str) -> bool {
        self.for_open.contains(key)
    }

    /// Unfold the For line kept under `key`, or fold it again. Its card changes height, so the thread measures it again.
    fn fold_for(&mut self, key: &str, cx: &mut Context<Self>) {
        if !self.for_open.remove(key) {
            self.for_open.insert(key.to_string());
        }
        self.pages.values().for_each(|page| page.list.remeasure());
        cx.notify();
    }
}

/// The element id, and the fold key, of a card band's For line.
pub(super) fn band_for_id(key: &str) -> String {
    format!("band-for:{key}")
}

/// The header band: the kind's tile, the title, the revision and where it stands, and under them what it is for.
pub(super) fn band(look: &Look, head: Head, open: bool, cx: &Context<JobView>) -> AnyElement {
    let ink = head.stand.ink();
    let top = div()
        .flex()
        .items_center()
        .min_w_0()
        .gap(look.length(token::SPACE_3))
        .child(tile(look, head.form))
        .child(
            div()
                .id(SharedString::from(format!("band-title:{}", head.key)))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(look.length(token::TEXT_BASE))
                .line_height(look.length(token::LEADING_BASE))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_DEFAULT))
                .tooltip(tip(head.title.to_string()))
                .child(SharedString::from(head.title.to_string())),
        )
        .children(head.revision.map(|(number, said)| revision_chip(look, format!("revision-tag:{}", head.key), number, said)))
        .children(head.yours.map(|said| yours_pill(look, format!("yours:{}", head.key), said)))
        .child(state_chip(look, format!("state:{}", head.key), head.stand, head.words, head.named));
    let under = for_sentence(head.for_line).map(|text| for_line(look, band_for_id(head.key), text, open, cx));
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_1) + look.length(token::BORDER_WIDTH) * 2.)
        .px(look.length(token::SPACE_4))
        .py(look.length(token::SPACE_3))
        // The frame clips to a rectangle, so the band rounds its own top to sit inside the card's corners.
        .rounded_t(look.length(token::RADIUS_LG) * 1.5 - look.length(token::BORDER_WIDTH))
        .bg(mixed(look, ink, 0.18))
        .border_b(look.length(token::BORDER_WIDTH))
        .border_color(look.color(ink).opacity(0.4))
        .child(top)
        .children(under)
        .into_any_element()
}

/// The card's frame: rounded at radius-lg times one and a half, a raised fill, a hairline and a shadow. A narrow
/// thread lets it reach a little past the words, as the sketch card does, so the acts fit one row.
pub(super) fn frame(look: &Look, bleed: bool) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .when(bleed, |body| body.mx(-(look.length(token::SPACE_4) + look.length(token::SPACE_1))))
        .overflow_hidden()
        .rounded(look.length(token::RADIUS_LG) * 1.5)
        .bg(look.color(token::BG_RAISED))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .shadow(look.shadows(token::SHADOW_CARD))
}

/// The most the first screen shows, in px: five of the card's 48 px steps.
pub(super) fn most(look: &Look) -> gpui::Pixels {
    look.length(token::SPACE_12) * 5.
}

/// The first screen's well: sunken, a hairline edge, cut at 240 with a fade at its foot where it runs on.
pub(super) fn well(look: &Look, cut: bool, inside: AnyElement) -> AnyElement {
    let sunken = look.color(token::BG_SUNKEN);
    div()
        .px(look.length(token::SPACE_4))
        .py(look.length(token::SPACE_3))
        .child(
            div()
                .relative()
                .overflow_hidden()
                .max_h(most(look))
                .bg(sunken)
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .px(look.length(token::SPACE_4))
                .py(look.length(token::SPACE_3))
                .child(inside)
                .when(cut, |well| {
                    well.child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(look.length(token::SPACE_12))
                            // The well's own corners: the fade must not paint square past them or over its hairline.
                            .rounded_b(look.length(token::RADIUS_LG) - look.length(token::BORDER_WIDTH))
                            .bg(gpui::linear_gradient(180., gpui::linear_color_stop(sunken.opacity(0.), 0.), gpui::linear_color_stop(sunken, 1.))),
                    )
                })
                .into_any_element(),
        )
        .into_any_element()
}

/// The shapes of a screen that has not come, as the page's own tab draws them.
pub(super) fn shapes(look: &Look) -> AnyElement {
    use gpui::AnimationExt as _;
    let bar = |width: f32| div().h(look.length(token::SPACE_3)).w(gpui::relative(width)).rounded(look.length(token::RADIUS_SM)).bg(look.color(token::FG_DEFAULT).opacity(0.07));
    labelled(
        div().id("page-card-loading").w_full().child(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .child(bar(0.4))
                .child(bar(1.0))
                .child(bar(0.85))
                .child(bar(0.6))
                .with_animation(
                    "page-card-loading-pulse",
                    gpui::Animation::new(look.duration(token::DURATION_PULSE)).repeat().with_easing(gpui::pulsating_between(0.5, 1.)),
                    |shapes, at| shapes.opacity(at),
                ),
        ),
        Role::Status,
        "Loading",
    )
    .into_any_element()
}

/// What a card's acts are, which the handler of each card answers.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Act {
    Approve,
    Ask,
    Send,
    Cancel,
    Dismiss,
    Archive,
    Open,
    Edit,
    /// Land it without trying it, on a Ready to try card.
    Skip,
}

/// The act a key names on a card with nothing open in it. A and C answer and E edits only while it asks; D dismisses
/// while it asks and archives where it does not; Enter opens.
pub(super) fn key_act(key: &str, asking: bool, editable: bool, openable: bool) -> Option<Act> {
    match key {
        "a" if asking => Some(Act::Approve),
        "c" if asking => Some(Act::Ask),
        "e" if asking && editable => Some(Act::Edit),
        "d" => Some(if asking { Act::Dismiss } else { Act::Archive }),
        "enter" if openable => Some(Act::Open),
        _ => None,
    }
}

/// What a card does for each act.
pub(super) type Do = Rc<dyn Fn(&mut JobView, Act, &mut Window, &mut Context<JobView>)>;

/// What the footer needs to draw and to answer.
pub(super) struct Foot {
    pub ix: usize,
    pub key: String,
    /// Put to him and not answered: Approve and Ask for changes show, and Dismiss where Archive would.
    pub asking: bool,
    /// Archive is offered where it does not ask, unless it is folded away already.
    pub archivable: bool,
    pub openable: bool,
    pub editable: bool,
    /// Whether this footer's note box takes ⌘↵ itself; a card with a commit of its own says no.
    pub commit: bool,
    /// The route Fleet carries the answer on, for the row to dim where it does not run.
    pub route: &'static str,
    pub run: Do,
}

/// The footer's padding and top hairline, around whatever the card puts in it.
pub(super) fn foot_box(look: &Look) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_4))
        .py(look.length(token::SPACE_3))
        .border_t(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_SUBTLE))
}

/// Whether a card drawn at `ix` offers Open: not the one drawn inside the page's own tab, where the page is open already.
pub(super) fn openable(ix: usize) -> bool {
    ix != super::acts::SHEET
}

pub(super) fn ghost(look: &Look, foot: &Foot, id: &str, name: &'static str, cap: &'static str, said: &'static str, act_is: Act, cx: &Context<JobView>) -> AnyElement {
    let (run, key) = (foot.run.clone(), format!("{id}:{}", foot.key));
    let opens = act_is == Act::Open;
    labelled(
        act(look, key, name, Kind::Ghost, cap, true)
            .tooltip(tip(said))
            // Open takes the focus in Tab's order and answers Enter and Space on its own: the key goes no further to the card, whose own Enter would open the page a second time.
            .when(opens, |button| {
                button
                    .tab_index(0)
                    .focus_visible(|style| style.border_color(look.color(token::ACCENT)))
                    .on_key_down(|event: &gpui::KeyDownEvent, _, cx| {
                        if !event.keystroke.modifiers.modified() && matches!(event.keystroke.key.as_str(), "enter" | "space") {
                            cx.stop_propagation();
                        }
                    })
            })
            .on_click(cx.listener(move |this, _, window, cx| {
                // A press on a ghost act is its alone, never the band's or the folded line's under it.
                cx.stop_propagation();
                run(this, act_is, window, cx)
            })),
        Role::Button,
        name,
    )
    .into_any_element()
}

impl JobView {
    /// The footer: Approve and Ask for changes while it asks, then Dismiss where it asks and Archive where it does not,
    /// and Open. Ask for changes opens the note box in their place. `extras` stand in the right group before Dismiss.
    pub(super) fn band_footer(&self, foot: &Foot, extras: Vec<AnyElement>, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = foot.key.as_str();
        let mut column = div().flex().flex_col().gap(look.length(token::SPACE_2));
        if (!foot.asking || !page.cards.modes.contains_key(key)) && self.holds_kept(key) {
            page.cards.kept_seen.borrow_mut().push((key.to_string(), foot.ix, foot.asking, true));
        }
        if let Some(why) = page.cards.said.get(key) {
            column = column.child(refusal(look, key, why.clone()));
        }
        if foot.asking && page.cards.modes.get(key) == Some(&Mode::Note) {
            return column.child(self.band_note(foot, page, look, cx)).into_any_element();
        }
        let group = || div().flex().flex_none().items_center().gap(look.length(token::SPACE_2));
        let row = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2));
        let row = if foot.asking {
            let (approve, ask) = (foot.run.clone(), foot.run.clone());
            row.child(
                group()
                    .child(labelled(
                        act(look, format!("approve:{key}"), "Approve", Kind::Approve, "A", true)
                            .tooltip(tip("Approve it as it stands"))
                            .on_click(cx.listener(move |this, _, window, cx| approve(this, Act::Approve, window, cx))),
                        Role::Button,
                        "Approve",
                    ))
                    .child(labelled(
                        act(look, format!("ask:{key}"), "Ask for changes", Kind::Secondary, "C", true)
                            .tooltip(tip("Send it back with a note"))
                            .on_click(cx.listener(move |this, _, window, cx| ask(this, Act::Ask, window, cx))),
                        Role::Button,
                        "Ask for changes",
                    )),
            )
        } else {
            row
        };
        let edit = (foot.asking && foot.editable).then(|| ghost(look, foot, "edit", "Edit", "E", "Change its words before you answer", Act::Edit, cx));
        let away = if foot.asking {
            Some(ghost(look, foot, "dismiss", "Dismiss", "D", "Put it away with no answer", Act::Dismiss, cx))
        } else if foot.archivable {
            Some(ghost(look, foot, "archive", "Archive", "D", "Fold it away from your list", Act::Archive, cx))
        } else {
            None
        };
        let open = foot.openable.then(|| ghost(look, foot, "open", "Open", "\u{21b5}", "Read it on its own", Act::Open, cx));
        let row = row.child(group().flex_shrink_1().flex_wrap().min_w_0().ml_auto().justify_end().children(extras).children(edit).children(away).children(open));
        column.child(super::acts::gated(row.id(SharedString::from(format!("answers:{key}"))), self.off_shown_to(foot.route, cx))).into_any_element()
    }

    /// What should change: the note, with Cancel and Send under it.
    pub(super) fn band_note(&self, foot: &Foot, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        self.note_under(foot, false, page, look, cx)
    }

    /// The same note. `lead` puts Send first at the left, as every row of the Needs you card stands.
    pub(super) fn note_under(&self, foot: &Foot, lead: bool, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = foot.key.as_str();
        // A draft's notes on its words go back with no words of their own.
        let noted = self.shown.as_ref().is_some_and(|job| !self.draft_item_notes(job, key.strip_prefix("review:").unwrap_or(key)).is_empty());
        let blank = self.typed_in(key, Mode::Note, cx).trim().is_empty() && !noted;
        if foot.commit {
            let run = foot.run.clone();
            // `⌘Enter` in the box sends it back, as Send does.
            page.keys.commit(key, Some(Rc::new(move |this: &mut JobView, window: &mut Window, cx: &mut Context<JobView>| run(this, Act::Send, window, cx))));
        }
        let reveal = page.cards.reveal.get(key).cloned().map(|flag| {
            let (me, ix, scroll) = (cx.entity().downgrade(), foot.ix, self.body_scroll.clone());
            gpui::canvas(
                move |bounds, _, cx| {
                    if flag.replace(false) {
                        let me = me.clone();
                        let scroll = scroll.clone();
                        cx.defer(move |cx| {
                            // In a tab the box and its Send scroll into view in the tab's body; in the thread, the card does.
                            if ix == super::acts::SHEET {
                                reveal_in(&scroll, bounds);
                            }
                            let _ = me.update(cx, |this, cx| this.reveal_card(ix, cx));
                        });
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        });
        let (esc, cancel, send) = (foot.run.clone(), foot.run.clone(), foot.run.clone());
        let cancel = labelled(
            act(look, format!("cancel:{key}"), "Cancel", Kind::Ghost, "Esc", true).tooltip(tip("Keep it as it is")).on_click(cx.listener(move |this, _, window, cx| cancel(this, Act::Cancel, window, cx))),
            Role::Button,
            "Cancel",
        );
        let send = labelled(
            act(look, format!("send-back:{key}"), "Send", Kind::Primary, "\u{2318}\u{21b5}", !blank)
                .when(!blank, |button| button.tooltip(tip("Send it back with this note")).on_click(cx.listener(move |this, _, window, cx| send(this, Act::Send, window, cx)))),
            Role::Button,
            "Send",
        );
        let buttons = div().flex().items_center().gap(look.length(token::SPACE_2));
        let buttons = if lead { buttons.child(send).child(cancel) } else { buttons.justify_end().child(cancel).child(send) };
        div()
            .relative()
            .flex()
            .flex_col()
            .gap(look.length(token::SPACE_2))
            .children(reveal)
            .capture_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                // A list open over the words is closed by Esc first; the box itself shuts on the next.
                if event.keystroke.key == "escape" && !event.keystroke.modifiers.modified() && !this.note_offering(cx) {
                    cx.stop_propagation();
                    esc(this, Act::Cancel, window, cx);
                }
            }))
            .child(
                div()
                    .text_size(look.length(token::TEXT_XS))
                    .line_height(look.length(token::LEADING_XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(look.color(token::FG_MUTED))
                    .child("What should change?"),
            )
            .children(self.box_of(key, Mode::Note, "What should change?", look, cx))
            .child(buttons)
            .into_any_element()
    }

    /// The card is whole in the thread again, now that it has its new height.
    pub(super) fn reveal_card(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(page) = self.shown.as_ref().and_then(|id| self.pages.get(id)) {
            if ix != super::acts::SHEET {
                let at = page.entry(ix);
                // A card taller than the thread is its first visible item, so revealing it would only bring its top; its foot is what has grown.
                let (view, card) = (page.list.viewport_bounds(), page.list.bounds_for_item(at));
                match card {
                    Some(card) if card.bottom() > view.bottom() => page.list.scroll_by(card.bottom() - view.bottom()),
                    _ => page.list.scroll_to_reveal_item(at),
                }
            }
        }
        cx.notify();
    }

    /// Ask for changes: the note box opens under the card, and is revealed again once it is drawn at its height.
    pub(super) fn ask_for_changes(&mut self, ix: usize, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_box(ix, key, Mode::Note, "", window, cx);
        self.reveal_note(key);
    }

    /// Ask for changes where the answer can carry pictures and tags: the note is a rich box.
    pub(super) fn ask_in_note(&mut self, ix: usize, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.open_note(ix, key, "What should change?", window, cx);
        self.reveal_note(key);
    }

    fn reveal_note(&mut self, key: &str) {
        if let Some(cards) = self.cards_mut() {
            cards.reveal.insert(key.to_string(), Rc::new(std::cell::Cell::new(true)));
        }
    }

    /// The note shuts and the keys go back to the card.
    pub(super) fn shut_band_note(&mut self, ix: usize, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.close_box(ix, key, cx);
        let spot = self.shown.as_ref().and_then(|id| self.pages.get(id)).and_then(|page| page.keys.spot_of(&format!("card:{key}")));
        if let Some(spot) = spot {
            window.focus(&spot.focus, cx);
        }
    }

    /// Archive folds the artifact away in his Artifacts tab with no verdict (`archive_artifact`).
    pub(super) fn archive_card(&mut self, ix: usize, key: &str, artifact: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = self.shown.clone() else { return };
        self.archived_here(&job, artifact, true);
        let body = ipc::encode(&ArtifactRef { artifact: artifact.to_string(), session_id: Some(SessionId::carried(job.to_string())) }).map_err(|why| format!("{why:?}"));
        self.post_card(job, ix, key.to_string(), "/sessions/artifacts/archive", body, window, cx);
        cx.notify();
    }

    /// Whether the card sits in a narrow thread.
    pub(super) fn band_narrow(&self, look: &Look) -> bool {
        self.pane.is_some_and(|width| width < look.length(token::SPACE_12) * 10.)
    }

    /// How wide a page's first screen draws, in whole points: the thread's width less the card's own insets and the well's.
    pub(super) fn first_screen_width(&self, look: &Look) -> u32 {
        let card = self.pane.unwrap_or(px(720.)) - look.length(token::SPACE_4) * 2. + if self.band_narrow(look) { (look.length(token::SPACE_4) + look.length(token::SPACE_1)) * 2. } else { px(0.) };
        let inset = look.length(token::SPACE_4) * 4. + look.length(token::BORDER_WIDTH) * 4.;
        f32::from(card - inset).max(120.).round() as u32
    }

    /// A page with a verdict, in one line as the sketch card folds: the page's glyph, the title, the verdict chip, the start of
    /// his words (all of them in a tooltip) and Archive at the right. A press opens the page, except in its own tab.
    #[allow(clippy::too_many_arguments)]
    fn folded_document(&self, foot: Foot, title: &str, revision: u32, stand: Stand, chip_words: Option<&str>, words: Option<&str>, here: bool, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = foot.key.clone();
        if self.holds_kept(&key) && !page.cards.modes.contains_key(&key) {
            page.cards.kept_seen.borrow_mut().push((key.clone(), foot.ix, false, true));
        }
        let said: Option<String> = words.map(|words| words.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|words| !words.is_empty());
        let parts = vec![
            div()
                .id(SharedString::from(format!("band-title:{key}")))
                .max_w(gpui::relative(0.45))
                .min_w_0()
                .truncate()
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .tooltip(tip(title.to_string()))
                .child(SharedString::from(title.to_string()))
                .into_any_element(),
            state_chip(look, format!("state:{key}"), stand, chip_words, None),
            div()
                .id(SharedString::from(format!("band-words:{key}")))
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(look.length(token::TEXT_XS))
                .text_color(look.color(token::FG_MUTED))
                .when_some(said, |one, said| one.tooltip(tip(said.clone())).child(SharedString::from(said)))
                .into_any_element(),
        ];
        let archive = foot.archivable.then(|| ghost(look, &foot, "archive", "Archive", "D", "Fold it away from your list", Act::Archive, cx));
        let run = foot.run.clone();
        let spot = page.keys.spot(&format!("card:{key}"), cx);
        let keys = foot.run.clone();
        let openable = !here;
        let line = self
            .quiet_base(&format!("document:{key}"), "scroll-text", parts, look)
            .track_focus(&spot.focus)
            .in_focus(|style| style.border_color(look.color(token::ACCENT)))
            .when(openable, |line| line.cursor_pointer().hover(|style| style.border_color(look.color(token::BORDER_STRONG))))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let key = if event.keystroke.key == "space" { "enter" } else { event.keystroke.key.as_str() };
                if let Some(act) = key_act(key, false, false, openable) {
                    cx.stop_propagation();
                    keys(this, act, window, cx);
                }
            }))
            .when(openable, |line| line.on_click(cx.listener(move |this, _, window, cx| run(this, Act::Open, window, cx))))
            .children(archive);
        labelled(line, Role::Article, format!("Document: {title}, Revision {revision}")).into_any_element()
    }

    /// A page in the thread, one card per page with its newest revision (`ThreadDocument`).
    pub(super) fn document_card(&self, ix: usize, card: &ThreadDocument, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = card.id.clone();
        let job = self.shown.clone().unwrap_or_default();
        let settled = settled_of(card.settled.as_ref(), page.cards.answers.get(&key));
        let kept = self.artifact_of(&job, &card.page);
        let archived = kept.is_some_and(|one| one.archived.is_some());
        let dismissed = page.cards.answers.get(&key) == Some(&Answer::Withdrawn) || kept.is_some_and(|one| matches!(one.state, ArtifactState::Dismissed | ArtifactState::Withdrawn) && settled.is_none());
        let stand = match (&settled, dismissed) {
            (Some((Said::Approved, _)), _) => Stand::Approved,
            (Some((Said::SentBack, _)), _) => Stand::SentBack,
            (None, true) => kept.filter(|one| one.state == ArtifactState::Withdrawn).map_or(Stand::Dismissed, |_| Stand::Withdrawn),
            (None, false) if card.asked => Stand::Asking,
            (None, false) => Stand::Reading,
        };
        let asking = stand == Stand::Asking && !archived;
        let here = !openable(ix);
        let revision = Some((card.revision, kept.and_then(|one| one.revisions.iter().find(|r| r.number == card.revision)).map_or_else(|| format!("Revision {}", card.revision), |r| revision_said(r.number, r.by, r.at.as_str()))));
        let yours = kept.and_then(|one| one.revisions.last()).filter(|last| last.by == ArtifactBy::Owner && last.number == card.revision).map(|last| format!("r{} is your edit", last.number));
        let head = band(
            look,
            Head { key: &key, title: &card.title, form: ArtifactForm::Page, stand, words: kept.and_then(|one| one.words.as_deref()), revision, yours, for_line: card.for_line.as_ref(), named: None },
            self.for_unfolded(&band_for_id(&key)),
            cx,
        );
        // The first screen: the page's own picture where one has come, shapes while it comes, nothing where it was refused.
        let width = self.first_screen_width(look);
        let want = PictureKey { job: job.to_string(), page: card.page.clone(), revision: card.revision, width, dark: look.tone() == crate::look::Tone::Dark };
        // A document written as blocks has no web page to take a picture of: its kind and first words stand for it.
        // A document written as blocks draws a card of its own, its miniature in place of a picture.
        let blocks = ipc::blocks::is_block_document(&card.page) && !here;
        let screen = if blocks {
            None
        } else {
            (!here).then(|| match self.picture_of(&want) {
            Some(Picture::Ready(image, height)) => {
                let (image, height) = (image.clone(), *height);
                Some(well(look, height > f32::from(most(look)) - f32::from(look.length(token::SPACE_3)) * 2., gpui::img(image).w(px(width as f32)).h(px(height)).rounded(look.length(token::RADIUS_SM)).into_any_element()))
            }
            Some(Picture::Failed) => None,
            _ => Some(self.asking_picture(&want, well(look, true, shapes(look)), cx)),
            })
        };
        let (name, page_name, id) = (card.title.clone(), card.page.clone(), key.clone());
        let run: Do = {
            let (id, page_name) = (id.clone(), page_name.clone());
            let revision = card.revision;
            Rc::new(move |this, act, window, cx| {
                let session = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
                let answer = |how: DocumentHow, words: Option<String>, extras: ipc::AnswerExtras| {
                    ipc::encode(&AnswerDocument { session_id: session.clone(), document: format!("document:{page_name}"), revision: revision.to_string(), how, words, extras }).map_err(|why| format!("{why:?}"))
                };
                match act {
                    Act::Approve => this.settle(ix, id.clone(), Answer::Approved, "/sessions/document/answer", answer(DocumentHow::Approved, None, Default::default()), window, cx),
                    Act::Ask => this.ask_in_note(ix, &id, window, cx),
                    Act::Send => {
                        let note = this.typed_in(&id, Mode::Note, cx).trim().to_string();
                        if !note.is_empty() {
                            let extras = this.extras_of(&id, Mode::Note, cx);
                            this.settle(ix, id.clone(), Answer::SentBack(note.clone()), "/sessions/document/answer", answer(DocumentHow::SentBack, Some(note), extras), window, cx);
                        }
                    }
                    Act::Cancel => this.shut_band_note(ix, &id, window, cx),
                    Act::Dismiss => {
                        let body = ipc::encode(&DismissWaiting { session_id: session.clone(), item_id: format!("document:{page_name}"), reason: None, misread: false }).map_err(|why| format!("{why:?}"));
                        this.settle(ix, id.clone(), Answer::Withdrawn, "/sessions/waiting/dismiss", body, window, cx);
                    }
                    Act::Archive => this.archive_card(ix, &id, &page_name, window, cx),
                    Act::Open => this.open_document(&page_name, window, cx),
                    Act::Edit | Act::Skip => {}
                }
            })
        };
        let foot = Foot { ix, key: key.clone(), asking, archivable: !archived, openable: !here, editable: false, commit: true, route: "/sessions/document/answer", run: run.clone() };
        let words = settled.as_ref().and_then(|(said, words)| (*said == Said::SentBack).then_some(words.as_deref()).flatten());
        // A card with a verdict is one line, in the thread and in the page's own tab alike.
        if matches!(stand, Stand::Approved | Stand::SentBack | Stand::Withdrawn | Stand::Dismissed) {
            return self.folded_document(foot, &card.title, card.revision, stand, kept.and_then(|one| one.words.as_deref()), words, here, page, look, cx);
        }
        // The Judge's press stands in the footer and what it found under it. A page's notes stand at the card's foot: the
        // card draws the page's first screen, and the reader draws its blocks.
        let judge = (!blocks || asking).then(|| self.judge_on_card(ix, &key, ipc::JudgeArtifact { kind: ipc::JudgeKind::Doc, id: card.page.clone(), title: card.title.clone() }, page, look, cx)).flatten();
        let (judge_press, judge_notes) = judge.map_or((None, None), |judge| (Some(judge.press), judge.notes));
        // The band and the screen are one press that opens the page.
        let open = run.clone();
        let open_mini = run.clone();
        let press = div()
            .id(SharedString::from(format!("page-press:{key}")))
            .flex()
            .flex_col()
            .when(!here, |press| press.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| open(this, Act::Open, window, cx))))
            .when(!blocks, |press| press.child(head))
            .when(blocks, |press| press.child(self.blocks_card(&job, &card.page, &key, &card.title, card.revision, stand, kept.and_then(|one| one.words.as_deref()), open_mini, look, cx)))
            .children(screen.flatten());
        let spot = page.keys.spot(&format!("card:{key}"), cx);
        let keys = run;
        let frame = frame(look, self.band_narrow(look))
            .id(SharedString::from(format!("document:{key}")))
            .track_focus(&spot.focus)
            .in_focus(|style| style.border_color(look.color(token::ACCENT)))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let noting = this.shown.as_ref().and_then(|job| this.pages.get(job)).is_some_and(|page| page.cards.modes.contains_key(&id));
                if noting {
                    return;
                }
                if let Some(act) = key_act(event.keystroke.key.as_str(), asking, false, !here) {
                    cx.stop_propagation();
                    keys(this, act, window, cx);
                }
            }))
            .child(press)
            .children(words.map(|words| div().px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_3)).child(quote(look, words))))
            .when(!blocks || asking, |card| card.child(foot_box(look).child(self.band_footer(&foot, judge_press.into_iter().collect(), page, look, cx))))
            .when(blocks && !asking, |card| card.child(self.blocks_card_foot(&foot, look, cx)))
            .children(judge_notes.map(|notes| div().px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_3)).child(notes)));
        labelled(frame, Role::Article, format!("Document: {name}, Revision {}", card.revision)).into_any_element()
    }
}

/// Who kept a revision and when, for its chip's tooltip.
pub(super) fn revision_said(number: u32, by: ArtifactBy, at: &str) -> String {
    let who = match by {
        ArtifactBy::Agent => "the Job",
        ArtifactBy::Owner => "you",
    };
    let when = super::acts::at_of(&ipc::Instant::carried(at)).map_or_else(String::new, |at| format!(", {}", at.format("%-d %b %H:%M")));
    format!("r{number} by {who}{when}")
}

/// Scrolls a body the least that brings `note` into view, its foot first: the box and the Send under it.
pub(super) fn reveal_in(scroll: &gpui::ScrollHandle, note: gpui::Bounds<gpui::Pixels>) {
    let view = scroll.bounds();
    let pad = px(16.);
    let mut by = (note.bottom() + pad - view.bottom()).max(px(0.));
    // A note taller than the body shows its top.
    if note.top() - by < view.top() {
        by = (note.top() - view.top()).max(px(0.));
    }
    if by > px(0.) {
        let top = (scroll.offset().y - by).clamp(-scroll.max_offset().y, px(0.));
        scroll.set_offset(gpui::point(scroll.offset().x, top));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_answers_only_while_the_card_asks_and_d_archives_where_it_does_not() {
        assert_eq!(key_act("a", true, false, true), Some(Act::Approve));
        assert_eq!(key_act("c", true, false, true), Some(Act::Ask));
        assert_eq!(key_act("d", true, false, true), Some(Act::Dismiss));
        assert_eq!(key_act("a", false, false, true), None);
        assert_eq!(key_act("c", false, false, true), None);
        assert_eq!(key_act("d", false, false, true), Some(Act::Archive));
        assert_eq!(key_act("enter", false, false, true), Some(Act::Open));
        assert_eq!(key_act("enter", true, false, false), None, "a card in its own tab has nothing to open");
    }

    #[test]
    fn a_card_in_the_thread_offers_open_and_the_one_in_its_own_tab_does_not() {
        use super::super::acts::SHEET;
        for asking in [true, false] {
            assert!(openable(0) && openable(7), "a card in the thread opens its page");
            assert_eq!(key_act("enter", asking, false, openable(3)), Some(Act::Open), "Enter opens it, asking or not");
            assert!(!openable(SHEET), "the page is open already in its own tab");
            assert_eq!(key_act("enter", asking, false, openable(SHEET)), None);
        }
    }

    #[test]
    fn the_for_lines_tooltip_holds_its_whole_sentence_and_no_links() {
        use ipc::{ArtifactLink, ArtifactLinkKind};
        let link = |label: &str| ArtifactLink { kind: ArtifactLinkKind::Link, label: label.into(), target: "https://example.com".into() };
        let line = ArtifactFor { text: Some(" The whole sentence ".into()), links: vec![link("#12"), link("Plan")] };
        assert_eq!(for_sentence(Some(&line)).map(for_tip).as_deref(), Some("For: The whole sentence"));
        assert_eq!(for_sentence(Some(&ArtifactFor { text: None, links: vec![link("#12")] })), None, "a line of links alone draws nothing");
        assert_eq!(for_sentence(Some(&ArtifactFor { text: Some("  ".into()), links: Vec::new() })), None);
    }

    #[gpui::test]
    fn a_press_on_the_for_line_unfolds_its_whole_sentence_and_a_press_again_folds_it(cx: &mut gpui::TestAppContext) {
        use super::super::parts_fold::{drawn, redraw, rooted_job};
        use crate::mock_parts::{ID, JOB};
        use ipc::{ArtifactLink, ArtifactLinkKind};
        let (view, cx) = rooted_job(cx, "artifact-parts", JOB, gpui::size(px(1100.), px(900.)), |_| {});
        let text = "Picks the step bar the Jobs list draws, and the words under it, and the pull request text that ships it. ".repeat(4);
        let text = text.trim().to_string();
        view.update(cx, |view, cx| {
            let one = view.artifact_mut(JOB, ID).expect("the artifact is held");
            one.for_line = Some(ArtifactFor { text: Some(text.clone()), links: vec![ArtifactLink { kind: ArtifactLinkKind::PullRequest, label: "#41".into(), target: "#41".into() }] });
            // Read whole in its own tab once it asks nothing: while it asks, the review sheet holds it, under the sheet's own head.
            one.parts.iter_mut().for_each(|part| part.asks = false);
            view.parts_changed(ID, cx);
        });
        view.update_in(cx, |view, window, cx| view.open_artifact_reader(ID, window, cx));
        redraw(cx);
        let name = format!("For: {text}");
        let line = |cx: &mut gpui::VisualTestContext| {
            cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().rev().find(|one| one.role == Role::Button && one.name == name).map(|one| one.bounds))
                .expect("the For line is drawn as a button")
        };
        assert!(!drawn(cx, Role::Label, "#41"), "the line carries no link");
        let folded = line(cx);
        cx.simulate_click(folded.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(view.read_with(cx, |view, _| view.for_unfolded(&band_for_id(ID))));
        let open = line(cx);
        assert!(open.size.height > folded.size.height * 1.5, "the whole sentence wraps to more lines: {folded:?} {open:?}");
        cx.simulate_click(open.center(), gpui::Modifiers::none());
        redraw(cx);
        assert!(!view.read_with(cx, |view, _| view.for_unfolded(&band_for_id(ID))));
        assert_eq!(line(cx).size.height, folded.size.height, "folded to one line again");
    }

    #[test]
    fn edit_has_its_key_only_where_the_card_can_be_edited_and_asks() {
        assert_eq!(key_act("e", true, true, true), Some(Act::Edit));
        assert_eq!(key_act("e", true, false, true), None);
        assert_eq!(key_act("e", false, true, true), None);
    }

    #[test]
    fn each_state_has_its_own_colour_and_word() {
        let all = [Stand::Asking, Stand::Approved, Stand::SentBack, Stand::Reading, Stand::Withdrawn, Stand::Dismissed];
        let words: std::collections::HashSet<_> = all.iter().map(|one| one.word()).collect();
        assert_eq!(words.len(), all.len());
        assert_eq!(Stand::of(ArtifactState::SentBack), Stand::SentBack);
        assert_eq!(Stand::Withdrawn.ink(), Stand::Dismissed.ink(), "withdrawn and dismissed share the killed colour");
    }

    #[test]
    fn a_revision_names_who_kept_it() {
        assert!(revision_said(3, ArtifactBy::Agent, "2026-11-14T10:42:00Z").starts_with("r3 by the Job"));
        assert!(revision_said(2, ArtifactBy::Owner, "2026-11-14T09:15:00Z").starts_with("r2 by you"));
    }
}
