//! The cards that put something to the person in the thread: a sketch, a document and a draft, and
//! the quiet file, window and judged rows (`job-view.md`, B1 and B3).
//!
//! What Fleet serves is drawn; what the person answers goes back through `answer_sketch`,
//! `answer_document`, `answer_waiting` and `dismiss_waiting`. A sketch card draws its scene shrunk
//! in a sunken pane (`crate::scene`), and a press opens it in a sheet of its own (`sketch_read`).

use chrono::{DateTime, Local};
use gpui::{div, prelude::*, AnyElement, Context, FontWeight, MouseButton, Role, SharedString};
use ipc::{
    AnswerSketch, AnswerWaiting, CardSettled, DismissWaiting, DraftHow, DraftSettled, Instant,
    SessionId, SessionRow, SketchHow, ThreadDocument, ThreadSketch,
};

use std::rc::Rc;

use super::acts::{button, refusal, Answer, Mode, Tone, SHEET};
use super::band_card::{band, band_for_id, foot_box, frame as band_frame, key_act, well, Act, Do, Foot, Head, Stand};
use super::menus::teach_entries;
use super::pop::NUMBERED;
use super::rows::{glyph, mono, tip, Size};
use super::sketch_card::{act, Kind};
use super::{JobView, Page};
use crate::dropdown::Entry;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::scene::{Clock, Fit, Lens};

/// How the thread reads a card that was answered.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Said {
    Approved,
    SentBack,
}

fn encoded<T: serde::Serialize>(body: &T) -> Result<String, String> {
    ipc::encode(body).map_err(|why| format!("{why:?}"))
}

/// What a settled card says, and its mark.
fn settled_line(look: &Look, key: &str, said: Said, words: Option<&str>) -> AnyElement {
    let (word, icon, ink) = match said {
        Said::Approved => ("Approved", "badge-check", token::STEP_ADVANCED),
        Said::SentBack => ("Sent back", "reply", token::FG_MUTED),
    };
    div()
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .children((said == Said::SentBack).then_some(words).flatten().map(|words| quote(look, words)))
        .child(labelled(
            div()
                .id(SharedString::from(format!("settled:{key}")))
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_2))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_MUTED))
                .child(div().id(SharedString::from(format!("settled-mark:{key}"))).child(glyph(look, icon, Size::Mark, look.color(ink))).tooltip(tip(word)))
                .child(word),
            Role::Status,
            word,
        ))
        .into_any_element()
}

/// The note a card was sent back with: a quote with the person's colour at its edge.
pub(super) fn quote(look: &Look, words: &str) -> AnyElement {
    div()
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .border_l(look.length(token::BORDER_WIDTH) * 2.)
        .border_color(look.color(token::YOU_EDGE))
        .text_size(look.length(token::TEXT_SM))
        .line_height(look.length(token::LEADING_SM))
        .text_color(look.color(token::FG_DEFAULT))
        .child(SharedString::from(words.to_string()))
        .into_any_element()
}

/// The sketch an approval is for.
pub(super) enum Subject {
    Sketch { sketch: String, drawn: Option<String> },
}

impl JobView {
    /// Approve, Send back and Withdraw, or how it was answered (`ApprovalAnswers`, B1.3).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn approval(
        &self,
        ix: usize,
        key: &str,
        subject: Subject,
        open: bool,
        withdraw: bool,
        settled: Option<(Said, Option<String>)>,
        inset: bool,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let noting = open && page.cards.modes.get(key) == Some(&Mode::Note);
        let note_blank = self.typed_in(key, Mode::Note, cx).trim().is_empty();
        if (!open || !page.cards.modes.contains_key(key)) && self.holds_kept(key) {
            page.cards.kept_seen.borrow_mut().push((key.to_string(), ix, open, true));
        }
        let subject = std::rc::Rc::new(subject);
        let job = self.shown.clone().unwrap_or_default();
        let session_id = SessionId::carried(job.to_string());
        let mut column = div().flex().flex_col().gap(look.length(token::SPACE_2)).when(inset, |c| c.px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_4)).pt(look.length(token::SPACE_2)));
        if noting {
            column = column.children(self.box_of(key, Mode::Note, "Note", look, cx));
        }
        if let Some((said, words)) = &settled {
            column = column.child(settled_line(look, key, *said, words.as_deref()));
        }
        if let Some(why) = page.cards.said.get(key) {
            column = column.child(refusal(look, key, why.clone()));
        }
        if open {
            let answer = {
                let (subject, session_id) = (subject.clone(), session_id.clone());
                move |how: SketchHow, words: Option<String>, extras: ipc::AnswerExtras| -> (&'static str, Result<String, String>) {
                    match &*subject {
                        Subject::Sketch { sketch, drawn } => (
                            "/sessions/sketch/answer",
                            encoded(&AnswerSketch { session_id: session_id.clone(), sketch: sketch.clone(), drawn: drawn.clone().unwrap_or_default(), how, words, extras }),
                        ),
                    }
                }
            };
            // Classic's `.armada-card-footer` row; native's roomier buttons wrap where a narrow card can't hold them.
            let footer = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2));
            let footer = if noting {
                let (send_key, cancel_key) = (key.to_string(), key.to_string());
                let answer = answer.clone();
                // `⌘Enter` in the Note box sends it back, as Send back does.
                let (commit_key, commit_answer) = (key.to_string(), answer.clone());
                page.keys.commit(
                    key,
                    Some(std::rc::Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| {
                        let note = this.typed_in(&commit_key, Mode::Note, cx).trim().to_string();
                        if !note.is_empty() {
                            let (route, body) = commit_answer(SketchHow::SentBack, Some(note.clone()), this.extras_of(&commit_key, Mode::Note, cx));
                            this.settle(ix, commit_key.clone(), Answer::SentBack(note), route, body, window, cx);
                        }
                    })),
                );
                footer
                    .child(labelled(
                        button(look, SharedString::from(format!("send-back:{key}")), "Send back", Tone::Primary, true, None, !note_blank).when(!note_blank, |b| {
                            b.on_click(cx.listener(move |this, _, window, cx| {
                                let note = this.typed_in(&send_key, Mode::Note, cx).trim().to_string();
                                let (route, body) = answer(SketchHow::SentBack, Some(note.clone()), this.extras_of(&send_key, Mode::Note, cx));
                                this.settle(ix, send_key.clone(), Answer::SentBack(note), route, body, window, cx);
                            }))
                        }),
                        Role::Button,
                        "Send back",
                    ))
                    .child(labelled(
                        button(look, SharedString::from(format!("cancel:{key}")), "Cancel", Tone::Ghost, true, None, true)
                            .on_click(cx.listener(move |this, _, _, cx| this.close_box(ix, &cancel_key, cx))),
                        Role::Button,
                        "Cancel",
                    ))
            } else {
                let (approve_key, note_key, withdraw_key) = (key.to_string(), key.to_string(), key.to_string());
                let Subject::Sketch { sketch: title_id, .. } = &*subject;
                let title_id = title_id.clone();
                let answer = answer.clone();
                let on_target = self.is_target(key);
                footer
                    .child(labelled(
                        button(look, SharedString::from(format!("approve:{key}")), "Approve", Tone::Primary, true, None, true).on_click(cx.listener(
                            move |this, _, window, cx| {
                                let (route, body) = answer(SketchHow::Approved, None, Default::default());
                                this.settle(ix, approve_key.clone(), Answer::Approved, route, body, window, cx);
                            },
                        )),
                        Role::Button,
                        "Approve",
                    ))
                    .child(labelled(
                        button(look, SharedString::from(format!("note:{key}")), "Send back", Tone::Secondary, true, None, true)
                            .on_click(cx.listener(move |this, _, window, cx| this.open_note(ix, &note_key, "Note", window, cx))),
                        Role::Button,
                        "Send back",
                    ))
                    .when(withdraw, |footer| {
                        footer.child(labelled(
                            super::acts::gated(button(look, SharedString::from(format!("withdraw:{key}")), "Withdraw", Tone::Ghost, true, None, true), self.off_shown(cx)).on_click(cx.listener(
                                move |this, _, window, cx| {
                                    let session_id = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
                                    let body = encoded(&DismissWaiting { session_id, item_id: title_id.clone(), reason: None, misread: false });
                                    this.settle(ix, withdraw_key.clone(), Answer::Withdrawn, "/sessions/waiting/dismiss", body, window, cx);
                                },
                            )),
                            Role::Button,
                            "Withdraw",
                        ))
                    })
                    .when(on_target, |footer| footer)
            };
            column = column.child(labelled(super::acts::gated(footer.id(SharedString::from(format!("answers:{key}"))), self.off_shown_to("/sessions/sketch/answer", cx)), Role::Toolbar, "Answers"));
        }
        column.into_any_element()
    }

    /// The pinned drawing's height: Classic's six space-12, or less where the thread's own height cannot hold the card
    /// round it and the rows after it (Thinking, the box) cannot, so the pin stands whole and the thread following its tail does not cut the top off.
    fn pin_drawing_height(&self, look: &Look) -> gpui::Pixels {
        let most = look.length(token::SPACE_12) * 6.;
        // The height the list had when last drawn: the list is borrowed while its items draw, so it cannot be asked here.
        let Some(room) = self.pane_height else { return most };
        // A narrow thread wraps the band and the answers onto more lines, which take their room too.
        let wraps = self.pane.is_some_and(|width| width < look.length(token::SPACE_12) * 10.);
        let around = look.length(token::SPACE_12) * if wraps { 6. } else { 4.5 };
        (room - around).max(look.length(token::SPACE_12) * 2.).min(most)
    }

    /// The newest sketch put to the person, pinned after the plan (`SketchPin`, B1.4).
    pub(super) fn sketch_pin(&self, ix: usize, card: &ThreadSketch, page: &Page, look: &Look, cx: &Context<Self>) -> AnyElement {
        let key = format!("pin:{}", card.id);
        let optimistic = page.cards.pressed(&key, card);
        let settled = settled_of(card.settled.as_ref(), optimistic);
        let folded = self.folded(&key, false);
        let revisions = card.revisions.len();
        let picked = picked_revision(&page.cards.revision, &key, revisions);
        let shown_earlier = picked.is_some_and(|at| at + 1 < revisions);
        let drawn = self.drawn_of(&card.sketch, cx);
        let (scene_key, scene) = shown_scene(card, picked);
        let plays = scene.as_ref().is_some_and(|scene| crate::scene::plays(scene));
        let playing = page.cards.playing.as_ref().filter(|(at, _)| *at == key).map(|(_, since)| *since);
        let (open_card, open_shown) = (card.id.clone(), key.clone());
        let open = labelled(
            div()
                .id(SharedString::from(format!("pin-open:{key}")))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(look.length(token::H_CONTROL_SM))
                .rounded(look.length(token::RADIUS_MD))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tooltip(tip("Open in the panel"))
                .child(glyph(look, "maximize-2", Size::Small, look.color(token::FG_MUTED)))
                .on_click(cx.listener(move |this, _, window, cx| this.read_sketch(&open_card, &open_shown, window, cx))),
            Role::Button,
            "Open in the panel",
        );
        let tools = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .ml_auto()
            .child(self.revision_button(ix, &key, &card.title, revisions, picked, false, look, cx))
            .child(open)
            .child(labelled(
                div()
                    .id(SharedString::from(format!("fold:{key}")))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .size(look.length(token::H_CONTROL_SM))
                    .rounded(look.length(token::RADIUS_MD))
                    .cursor_pointer()
                    .hover(|style| style.bg(look.color(token::BG_HOVER)))
                    .tooltip(tip(if folded { "Unfold" } else { "Fold" }))
                    .child(glyph(look, if folded { "chevron-right" } else { "chevron-down" }, Size::Small, look.color(token::FG_MUTED)))
                    .on_click({
                        let fold_key = key.clone();
                        cx.listener(move |this, _, _, cx| this.fold_card(ix, &fold_key, false, cx))
                    }),
                Role::Button,
                if folded { "Unfold" } else { "Fold" },
            ));
        // The title keeps its width: the bell and the tools wrap under it where the row is too narrow for all.
        let band = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_color(look.color(token::FG_MUTED))
            .child(div().flex_none().child(glyph(look, "pencil-ruler", Size::Small, look.color(token::FG_MUTED))))
            .child(super::rows::eyebrow(look, &card.title).flex_grow(1.).min_w_0().max_w_full().truncate().text_color(look.color(token::FG_MUTED)))
            .child(div().flex_none().id(SharedString::from(format!("pin-mark:{key}"))).child(glyph(look, "bell-ring", Size::Mark, look.color(token::STEP_WAITING))).tooltip(tip("Sketch waiting for approval")))
            .child(tools);
        let open = settled.is_none() && !shown_earlier;
        let aim = key.clone();
        labelled(
            div()
                .id(SharedString::from(format!("sketch-pin:{key}")))
                .mx(-(look.length(token::SPACE_4) + look.length(token::SPACE_1)))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_2))
                .p(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_DEFAULT))
                .bg(look.color(token::BG_RAISED))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, _, _, cx| {
                    this.aim(&aim);
                    cx.notify();
                }))
                .child(band)
                .when(!folded, |pin| {
                    let hover_key = key.clone();
                    pin.child(
                        div()
                            .id(SharedString::from(format!("pin-drawing:{key}")))
                            .h(self.pin_drawing_height(look))
                            .rounded(look.length(token::RADIUS_MD))
                            .border(look.length(token::BORDER_WIDTH))
                            .border_color(look.color(token::BORDER_SUBTLE))
                            .bg(look.color(token::BG_SUNKEN))
                            .overflow_hidden()
                            .on_hover(cx.listener(move |this, over: &bool, _, cx| this.sketch_pointed(&hover_key, Some(*over), None, plays, cx)))
                            .children(scene.map(|scene| drawn_against(card, picked, &scene_key, scene, true, Fit::Reading, Clock::both(playing), Lens::default()))),
                    )
                })
                .child(self.approval(ix, &key, Subject::Sketch { sketch: card.sketch.clone(), drawn }, open, true, settled, false, page, look, cx)),
            Role::Article,
            format!("Sketch to approve: {}", card.title),
        )
        .into_any_element()
    }

    /// `detail.drawn` of the ledger sketch, which an answer names back.
    pub(super) fn drawn_of(&self, sketch: &str, cx: &gpui::App) -> Option<String> {
        let job = self.shown.as_ref()?;
        drawn_in(&self.record(job, cx)?.attachments, sketch)
    }

    /// The button that names the revision shown, and opens the menu of them.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn revision_button(&self, ix: usize, key: &str, title: &str, revisions: usize, picked: Option<usize>, chip: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
                let shown = picked.map_or(revisions, |at| at + 1);
                let (menu_key, menu_title) = (key.to_string(), title.to_string());
                labelled(
                    div()
                        .id(SharedString::from(format!("revision:{key}")))
                        .flex_none()
                        .px(look.length(token::SPACE_2))
                        .rounded(look.length(if chip { token::RADIUS_SM } else { token::RADIUS_MD }))
                        .text_size(look.length(if chip { token::TEXT_2XS } else { token::TEXT_XS }))
                        .line_height(look.length(if chip { token::LEADING_2XS } else { token::LEADING_SM }))
                        .text_color(look.color(token::FG_MUTED))
                        .when(chip, |chip| chip.font_family(mono(look)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT)))
                        .cursor_pointer()
                        .hover(|style| style.bg(look.color(token::BG_HOVER)).text_color(look.color(token::FG_DEFAULT)))
                        .tooltip(tip("Revision"))
                        .child(if chip { format!("r{shown}") } else { format!("Revision {shown}") })
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, event: &gpui::MouseDownEvent, window, cx| {
                                let entries: Vec<Entry> = (1..=revisions.min(NUMBERED.len()))
                                    .rev()
                                    .map(|n| Entry::Choice { id: NUMBERED[n - 1], label: format!("Revision {n}").into(), on: n == shown })
                                    .collect();
                                let key = menu_key.clone();
                                this.open_pop(
                                    format!("Revision of {menu_title}"),
                                    entries,
                                    event.position,
                                    false,
                                    None,
                                    move |this, id, _, cx| {
                                        let n = NUMBERED.iter().position(|one| *one == id).map_or(revisions, |at| at + 1);
                                        if let Some(page) = this.shown.clone().and_then(|job| this.pages.get_mut(&job)) {
                                            if n >= revisions {
                                                page.cards.revision.remove(&key);
                                            } else {
                                                page.cards.revision.insert(key.clone(), (n - 1, revisions));
                                            }
                                        }
                                        this.card_changed(ix, cx);
                                    },
                                    window,
                                    cx,
                                );
                            }),
                        ),
                    Role::Button,
                    format!("Revision {shown}"),
                )
.into_any_element()
    }

    /// A document revision the Job kept (B1.5), as its page's card in the Band look (`band_card.rs`).
    pub(super) fn document(&self, ix: usize, card: &ThreadDocument, page: &Page, look: &Look, _now: DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        self.document_card(ix, card, page, look, cx)
    }

    /// A file, a window or a judged reading the Job showed: a quiet card with a glyph and a name.
    pub(super) fn quiet_base(&self, id: &str, icon: &'static str, parts: Vec<AnyElement>, look: &Look) -> gpui::Stateful<gpui::Div> {
        div()
            .id(SharedString::from(format!("quiet:{id}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .w_full()
            .min_w_0()
            .px(look.length(token::SPACE_4))
            .py(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .bg(look.color(token::FG_DEFAULT).opacity(0.04))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::FG_DEFAULT).opacity(0.07))
            .text_size(look.length(token::TEXT_SM))
            .line_height(look.length(token::LEADING_SM))
            .text_color(look.color(token::FG_DEFAULT))
            .child(glyph(look, icon, Size::Mark, look.color(token::FG_MUTED)))
            .children(parts)
    }

    pub(super) fn quiet(&self, id: &str, icon: &'static str, label: String, parts: Vec<AnyElement>, look: &Look) -> AnyElement {
        labelled(self.quiet_base(id, icon, parts, look), Role::Row, label).into_any_element()
    }

    /// A file the Job showed. A picture draws under its name, and a press opens it larger; any other file opens
    /// in the side panel, read as Fleet keeps it.
    pub(super) fn file_row(&self, id: &str, path: &str, name: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let parts = vec![
            div().flex_none().child("Opened").into_any_element(),
            // From no width, so a long name stays on the glyph's line and truncates at the row's end.
            div().flex_1().min_w_0().truncate().font_family(mono(look)).child(SharedString::from(name.to_string())).into_any_element(),
        ];
        let label = format!("Opened {name}");
        if let Some(picture) = super::pictures::read_picture(path) {
            let tile = self.picture_tile(&picture, look, cx);
            let line = self.quiet_base(id, "image", parts, look).flex_wrap().children(tile.map(|tile| div().w_full().child(tile)));
            return labelled(line, Role::Row, label).into_any_element();
        }
        let path = path.to_string();
        let line = self
            .quiet_base(id, "file", parts, look)
            .cursor_pointer()
            .hover(|style| style.border_color(look.color(token::BORDER_STRONG)))
            .on_click(cx.listener(move |this, _, window, cx| this.open_shown_file(path.clone(), window, cx)));
        labelled(line, Role::Button, label).into_any_element()
    }

    /// A reading that finished. A press opens the plan at its notes; the other artifacts open in panes the Job panes step draws.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn judged_row(&self, id: &str, artifact: &ipc::JudgeArtifact, at: &Instant, page: &Page, look: &Look, now: DateTime<Local>, cx: &Context<Self>) -> AnyElement {
        // Words and the cards of the thread are drawn as a card, with their notes under it.
        if super::judge_cards::in_thread(artifact.kind) {
            return self.judged_card(id, artifact, at, page, look, now, cx);
        }
        let title = &artifact.title;
        let parts = vec![
            div().flex_none().child("Judged").into_any_element(),
            div().min_w_0().truncate().font_family(mono(look)).child(SharedString::from(title.to_string())).into_any_element(),
            div().flex_1().into_any_element(),
            self.stamp(at, look, now, true, cx),
        ];
        let spot = page.keys.spot(&format!("judged:{id}"), cx);
        let plan = artifact.kind == ipc::JudgeKind::Plan;
        let row = self
            .quiet_base(id, "scale", parts, look)
            .track_focus(&spot.focus)
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::FG_DEFAULT).opacity(0.08)))
            .focus_visible(|style| style.bg(look.color(token::BG_HOVER)))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if plan && matches!(event.keystroke.key.as_str(), "enter" | "space") && !event.keystroke.modifiers.modified() {
                    cx.stop_propagation();
                    this.show_notes(window, cx);
                }
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                if plan {
                    this.show_notes(window, cx);
                }
            }));
        labelled(row, Role::Button, format!("Judged {title}")).into_any_element()
    }

    /// A walk the Job showed: a press opens it as its row in Now and in the Walks tab do.
    pub(super) fn window_row(&self, id: &str, title: &str, url: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let parts = vec![div().min_w_0().truncate().child(SharedString::from(title.to_string())).into_any_element()];
        let url = url.to_string();
        let line = self
            .quiet_base(id, "app-window", parts, look)
            .cursor_pointer()
            .hover(|style| style.border_color(look.color(token::BORDER_STRONG)))
            .on_click(cx.listener(move |this, _, window, cx| this.press_walk(&url, window, cx)));
        labelled(line, Role::Button, format!("Open window {title}")).into_any_element()
    }
}

/// How a card reads as answered: Fleet's word, else what the person just pressed.
pub(super) fn settled_of(data: Option<&CardSettled>, pressed: Option<&Answer>) -> Option<(Said, Option<String>)> {
    match pressed {
        Some(Answer::Approved) => return Some((Said::Approved, None)),
        Some(Answer::SentBack(words)) => return Some((Said::SentBack, Some(words.clone()))),
        _ => {}
    }
    data.map(|settled| (if settled.how == SketchHow::Approved { Said::Approved } else { Said::SentBack }, settled.words.clone()))
}

/// The revision he picked by hand, while no newer one has arrived: one that has takes its place, so a redraw is read.
pub(super) fn picked_revision(picks: &std::collections::HashMap<String, (usize, usize)>, key: &str, revisions: usize) -> Option<usize> {
    picks.get(key).copied().filter(|(at, of)| *of == revisions && *at < revisions).map(|(at, _)| at)
}

/// What names the newest drawing of a card. **A pinned card's id is its sketch's ledger id, the same under every redraw**, so the
/// time it was last drawn and how many revisions are kept ride in the key a scene is read and laid out by.
pub(super) fn newest_of(card: &ThreadSketch) -> String {
    format!("{}@{}#{}", card.id, card.at.as_str(), card.revisions.len())
}

/// The drawing a card shows, the revision picked or else the newest, and the key it is read and laid out by.
pub(super) fn shown_scene(card: &ThreadSketch, picked: Option<usize>) -> (String, Option<Rc<ipc::Scene>>) {
    let raw = picked.and_then(|at| card.revisions.get(at)).unwrap_or(&card.drawing);
    let key = format!("{}:{}", card.id, picked.map_or_else(|| "now".to_string(), |at| at.to_string()));
    let key = if picked.is_some() { key } else { format!("{}:now", newest_of(card)) };
    let scene = crate::scene::read(&key, raw);
    (key, scene)
}

/// What the shown revision is read against, with its title (`sketchAtRevision`): each revision
/// against the one before it and the first plain; the newest against the sketch the Job named
/// where it named one, drawn or not.
pub(super) fn shown_against(card: &ThreadSketch, picked: Option<usize>) -> Option<(String, Rc<ipc::Scene>)> {
    let count = card.revisions.len();
    // Revision `at` (from 1) read against the one before it, which the menu calls `Revision at`.
    let before = |at: usize| {
        let raw = card.revisions.get(at.checked_sub(1)?)?;
        crate::scene::read(&format!("{}:{}", card.id, at - 1), raw).map(|scene| (format!("Revision {at}"), scene))
    };
    if picked.is_none_or(|at| at + 1 >= count) {
        return match &card.against {
            Some(title) => card.against_drawing.as_ref().and_then(|raw| crate::scene::read(&format!("{}:against", newest_of(card)), raw)).map(|scene| (title.clone(), scene)),
            None => before(count.checked_sub(1)?),
        };
    }
    before(picked?)
}

/// The shown revision drawn, read against what it changes while `changes` is on.
#[allow(clippy::too_many_arguments)]
pub(super) fn drawn_against(card: &ThreadSketch, picked: Option<usize>, key: &str, scene: Rc<ipc::Scene>, changes: bool, fit: Fit, clock: Clock, lens: Lens) -> AnyElement {
    match shown_against(card, picked).filter(|_| changes) {
        Some((_, before)) => {
            let key = format!("{key}:changes");
            let (scene, changes) = crate::scene::against(&key, &before, &scene);
            crate::scene::view_changes(key.into(), scene, Some(changes), fit, clock, lens).into_any_element()
        }
        None => crate::scene::view(key.to_string().into(), scene, fit, clock, lens).into_any_element(),
    }
}

/// The pane a sketch's scene is drawn in, shrunk to fit. A scene that does not read draws nothing.
pub(super) fn glass(look: &Look, replaced: bool, scene: Option<AnyElement>) -> AnyElement {
    div()
        .flex_none()
        .h(look.length(token::H_ROW_UNIT) * 8.)
        .p(look.length(token::SPACE_2))
        .bg(look.color(token::BG_SUNKEN))
        .when(replaced, |glass| glass.opacity(0.5))
        .children(scene)
        .into_any_element()
}

impl JobView {
    /// The pointer or the keys came onto a sketch card or left it: it plays from the start while either is on it.
    pub(super) fn sketch_pointed(&mut self, key: &str, hover: Option<bool>, focus: Option<bool>, plays: bool, cx: &mut Context<Self>) {
        let Some(cards) = self.cards_mut() else { return };
        let set = |slot: &mut Option<String>, on: bool| {
            if on {
                *slot = Some(key.to_string());
            } else if slot.as_deref() == Some(key) {
                *slot = None;
            }
        };
        if let Some(on) = hover {
            set(&mut cards.pointed, on);
        }
        if let Some(on) = focus {
            set(&mut cards.focused, on);
        }
        let on = cards.pointed.as_deref() == Some(key) || cards.focused.as_deref() == Some(key);
        let playing = cards.playing.as_ref().is_some_and(|(at, _)| at == key);
        if on && plays && !playing {
            cards.playing = Some((key.to_string(), std::time::Instant::now()));
        } else if !on && playing {
            cards.playing = None;
        }
        cx.notify();
    }
}

// ---- the draft card (B3) ---------------------------------------------------------------------

/// What the draft is, from its row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum DraftKind {
    Draft,
    Workflow,
}

fn settled_word(kind: DraftKind, how: DraftHow) -> (&'static str, &'static str, bool) {
    match (kind, how) {
        (DraftKind::Workflow, DraftHow::Withdrawn) => ("Dismissed", "ban", false),
        (_, DraftHow::Approved) => ("Approved", "badge-check", true),
        (_, DraftHow::Fixed) => ("Approved with your fixes", "badge-check", true),
        (_, DraftHow::SentBack) => ("Sent back", "reply", false),
        (_, DraftHow::Withdrawn) => ("Withdrawn", "ban", false),
    }
}

impl JobView {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draft(
        &self,
        ix: usize,
        id: &str,
        at: &Instant,
        title: &str,
        text: &str,
        before: Option<&str>,
        settled: Option<&DraftSettled>,
        change: Option<i64>,
        headed: bool,
        page: &Page,
        look: &Look,
        now: DateTime<Local>,
        cx: &Context<Self>,
    ) -> AnyElement {
        let key = format!("draft:{id}");
        let kind = if change.is_some() { DraftKind::Workflow } else { DraftKind::Draft };
        let mode = page.cards.modes.get(&key).copied().unwrap_or(Mode::Read);
        let pressed = page.cards.answers.get(&key);
        let how: Option<(DraftHow, Option<String>)> = match pressed {
            Some(Answer::Approved) => Some((DraftHow::Approved, None)),
            Some(Answer::Fixed(words)) => Some((DraftHow::Fixed, Some(words.clone()))),
            Some(Answer::SentBack(words)) => Some((DraftHow::SentBack, Some(words.clone()))),
            Some(Answer::Withdrawn) | Some(Answer::Dismissed) => Some((DraftHow::Withdrawn, None)),
            _ => settled.map(|settled| (settled.how, settled.words.clone())),
        };
        let open = how.is_none();
        let editing = open && mode == Mode::Edit;
        let noting = open && mode == Mode::Note;
        if (!open || mode == Mode::Read) && self.holds_kept(&key) {
            page.cards.kept_seen.borrow_mut().push((key.clone(), ix, open, false));
        }
        let target = self.is_target(&key);
        // A draft is a card in the Band look; a proposed workflow change keeps its own card.
        if kind == DraftKind::Draft {
            return self.draft_in_band(ix, id, &key, at, title, text, before, how, mode, target, headed, page, look, cx);
        }
        let proposed = self.workflow_proposal(change, text, cx);
        let eyebrow_word = proposed.unwrap_or(if kind == DraftKind::Workflow { "Workflow" } else { "Draft" });
        // An open draft that proposes no change can become a page he reads; a paused Job keeps its turn
        // for its Resume, so the page it would be told of waits too.
        let to_page = (open && kind == DraftKind::Draft).then(|| {
            let paused = self.shown.as_ref().is_some_and(|job| self.paused(job, cx));
            let (page_key, draft_id, draft_title) = (key.clone(), id.to_string(), title.to_string());
            labelled(
                button(look, SharedString::from(format!("to-page:{key}")), "Make it a Document", Tone::Ghost, false, None, !paused)
                    .when(paused, |button| button.tooltip(tip("Resume the Job first")))
                    .when(!paused, |button| {
                        button.on_click(cx.listener(move |this, _, window, cx| this.make_document(ix, page_key.clone(), &draft_id, &draft_title, window, cx)))
                    }),
                Role::Button,
                "Make it a Document",
            )
        });
        let head = div()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .text_color(look.color(token::FG_MUTED))
            .flex_wrap()
            .child(super::rows::eyebrow(look, eyebrow_word).text_color(look.color(token::FG_MUTED)))
            // `armada-session-draft__at`'s `margin-inline-start: auto`; in a narrow card the act and the
            // time wrap under the word, still at the right, rather than run past the card's edge.
            .child(div().ml_auto().flex().flex_wrap().justify_end().items_center().gap(look.length(token::SPACE_2)).children(to_page).child(self.stamp(at, look, now, false, cx)));
        let shown_text = match &how {
            Some((DraftHow::Fixed, Some(words))) => words.clone(),
            _ => text.to_string(),
        };
        let more_before = self.text_it_replaces(ix, &key, before, look, cx);
        let mut body = div().flex().flex_col().gap(look.length(token::SPACE_3)).child(head).when(proposed.is_none(), |body| body.child(
            div()
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
                .text_color(look.color(token::FG_DEFAULT))
                .child(SharedString::from(title.to_string())),
        ));
        body = if editing {
            body.children(self.box_of(&key, Mode::Edit, "Draft text", look, cx))
        } else {
            let words = self.workflow_card(ix, &key, change, &shown_text, look, cx).unwrap_or_else(|| div().min_w_0().child(self.prose(format!("{key}:text"), &shown_text, look, cx)).into_any_element());
            // Words selected in an open draft take their own menu, Edit and Add note, in place of the selection bar.
            body.child(if open { self.block(page, &key, words, cx) } else { words })
        };
        body = body.children(more_before);
        if noting {
            body = body.children(self.box_of(&key, Mode::Note, "Note", look, cx));
        }
        if let Some((how, words)) = &how {
            let (word, icon, good) = settled_word(kind, *how);
            body = body
                .children(matches!(how, DraftHow::SentBack | DraftHow::Withdrawn).then_some(words.as_deref()).flatten().map(|words| quote(look, words)))
                .child(labelled(
                    div()
                        .id(SharedString::from(format!("settled:{key}")))
                        .flex()
                        .items_center()
                        .gap(look.length(token::SPACE_2))
                        .text_size(look.length(token::TEXT_XS))
                        .line_height(look.length(token::LEADING_SM))
                        .text_color(look.color(token::FG_MUTED))
                        .child(
                            div()
                                .id(SharedString::from(format!("settled-mark:{key}")))
                                .child(glyph(look, icon, Size::Mark, look.color(if good { token::STEP_ADVANCED } else { token::FG_MUTED })))
                                .tooltip(tip(word)),
                        )
                        .child(word),
                    Role::Status,
                    word,
                ));
        }
        if let Some(why) = page.cards.said.get(&key) {
            body = body.child(refusal(look, &key, why.clone()));
        }
        if open {
            body = body.child(self.draft_footer(ix, &key, id, kind, mode, text, &title, target, headed, false, None, None, page, look, cx));
        } else if !headed {
            page.keys.set(&key, None);
        }
        let name = format!("{}: {title}", eyebrow_word);
        let aim = key.clone();
        let spot = self.spot(page, &format!("card:{key}"), cx);
        let card = div()
            .id(SharedString::from(format!("card:{key}")))
            .track_focus(&spot.focus)
            .w_full()
            .p(look.length(token::PAD_CARD))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(if target && open { token::ACCENT } else { token::BORDER_DEFAULT }))
            .bg(look.color(token::BG_RAISED))
            .on_mouse_down(MouseButton::Left, cx.listener({
                let focus = spot.focus.clone();
                move |this, _, window, cx| {
                    this.aim(&aim);
                    // A box inside the card takes the press first; the card takes it when nothing in it did.
                    if !focus.contains_focused(window, cx) {
                        window.focus(&focus, cx);
                    }
                    cx.notify();
                }
            }))
            .child(body);
        let card = self.menu_on(card, &spot, "Draft", spot.focus.clone(), Rc::new(teach_entries), self.teach_pick("words", text.to_string(), Some(at.clone())), cx);
        labelled(card, Role::Article, name).into_any_element()
    }

    /// The toggle that opens the text a draft replaces, and the text under it once open.
    fn text_it_replaces(&self, ix: usize, key: &str, before: Option<&str>, look: &Look, cx: &Context<Self>) -> Option<gpui::Div> {
        before.map(|before| {

            let opened = self.open_in_card(&format!("{key}:before"));
            let key_before = format!("{key}:before");
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(look.length(token::SPACE_2))
                .child(labelled(
                    button(look, SharedString::from(format!("before:{key}")), "Text it replaces", Tone::Ghost, false, None, true)
                        .on_click(cx.listener(move |this, _, _, cx| this.flip_in_card(ix, &key_before, cx))),
                    Role::Button,
                    "Text it replaces",
                ))
                .children(opened.then(|| {
                    labelled(
                        div()
                            .id(SharedString::from(format!("replaced:{key}")))
                            .w_full()
                            .px(look.length(token::SPACE_3))
                            .py(look.length(token::SPACE_2))
                            .rounded(look.length(token::RADIUS_SM))
                            .bg(look.color(token::BG_SUNKEN))
                            .text_size(look.length(token::TEXT_SM))
                            .text_color(look.color(token::FG_MUTED))
                            .child(SharedString::from(before.to_string())),
                        Role::Group,
                        "The text it replaces",
                    )
                }))
        })
    }

    /// A draft as a card in the Band look (`band_card.rs`): its text in a well cropped at 240, and the acts in a footer.
    /// What it does is what it did: Approve, Edit and Make it a Document stay, and Ask for changes sends the note the
    /// Note box sent. The card's keys A, C, D, E and Enter work while it holds the focus and no box is open.
    #[allow(clippy::too_many_arguments)]
    fn draft_in_band(
        &self,
        ix: usize,
        id: &str,
        key: &str,
        at: &Instant,
        title: &str,
        text: &str,
        before: Option<&str>,
        how: Option<(DraftHow, Option<String>)>,
        mode: Mode,
        target: bool,
        headed: bool,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let job = self.shown.clone().unwrap_or_default();
        let (open, here) = (how.is_none(), ix == SHEET);
        let editing = open && mode == Mode::Edit;
        let stand = match &how {
            None => Stand::Asking,
            Some((DraftHow::Approved | DraftHow::Fixed, _)) => Stand::Approved,
            Some((DraftHow::SentBack, _)) => Stand::SentBack,
            Some((DraftHow::Withdrawn, _)) => Stand::Dismissed,
        };
        let artifact = format!("draft:{title}");
        let kept = self.artifact_of(&job, &artifact);
        let archived = kept.is_some_and(|one| one.archived.is_some());
        let last = kept.and_then(|one| one.revisions.last());
        let revision = last.map(|last| (last.number, super::band_card::revision_said(last.number, last.by, last.at.as_str())));
        let fixed = matches!(how, Some((DraftHow::Fixed, _)));
        let yours = match last {
            Some(last) if last.by == ipc::ArtifactBy::Owner => Some(format!("r{} is your edit", last.number)),
            _ if fixed => Some("Approved with your fixes".to_string()),
            _ => None,
        };
        let for_line = self.thread(&job, cx).and_then(|held| super::review::draft_row(&held.items, id)).and_then(|row| match row {
            SessionRow::Draft { for_line, .. } => for_line.as_ref(),
            _ => None,
        });
        let words_said = how.as_ref().and_then(|(how, words)| matches!(how, DraftHow::SentBack | DraftHow::Withdrawn).then_some(words.as_deref()).flatten());
        let head = band(look, Head { key, title, form: ipc::ArtifactForm::Draft, stand, words: kept.and_then(|one| one.words.as_deref()), revision, yours, for_line, named: fixed.then_some("Approved with your fixes") }, self.for_unfolded(&band_for_id(key)), cx);
        let shown_text = match &how {
            Some((DraftHow::Fixed, Some(words))) => words.clone(),
            _ => text.to_string(),
        };
        let screen = if editing {
            div().px(look.length(token::SPACE_4)).py(look.length(token::SPACE_3)).children(self.box_of(key, Mode::Edit, "Draft text", look, cx)).into_any_element()
        } else {
            // Drawn as blocks once its page is held; its Markdown until then.
            let drawn = (!here).then(|| self.draft_drawn("card", &job, id)).flatten().unwrap_or_else(|| self.prose(format!("{key}:text"), &shown_text, look, cx));
            let prose = div().min_w_0().child(drawn).into_any_element();
            // Words selected in an open draft take their own menu, Edit and Add note, in place of the selection bar.
            let prose = if open { self.block(page, key, prose, cx) } else { prose };
            well(look, shown_text.len() > 480 || shown_text.lines().count() > 8, prose)
        };
        let run = self.draft_run(ix, id, key, title, text);
        // The Judge's press stands in the footer and what it found under it, inside the card.
        let judge = self.judge_on_card(ix, key, ipc::JudgeArtifact { kind: ipc::JudgeKind::Draft, id: id.to_string(), title: title.to_string() }, page, look, cx);
        let (judge_press, judge_notes) = judge.map_or((None, None), |judge| (Some(judge.press), judge.notes));
        let copy = self.draft_copy_press(key, &shown_text, look, cx);
        let inner = if open {
            self.draft_footer(ix, key, id, DraftKind::Draft, mode, text, title, target, headed, true, judge_press, Some(copy), page, look, cx)
        } else {
            if !headed {
                page.keys.set(key, None);
            }
            let foot = Foot { ix, key: key.to_string(), asking: false, archivable: !archived, openable: !here, editable: false, commit: false, route: "/sessions/waiting/answer", run: run.clone() };
            self.band_footer(&foot, judge_press.into_iter().chain(std::iter::once(copy)).collect(), page, look, cx)
        };
        let inner = match (editing, page.cards.said.get(key)) {
            (true, Some(why)) => div().flex().flex_col().gap(look.length(token::SPACE_2)).child(refusal(look, key, why.clone())).child(inner).into_any_element(),
            _ => inner,
        };
        let spot = self.spot(page, &format!("card:{key}"), cx);
        let (aim, name) = (key.to_string(), format!("Draft: {title}"));
        let (opens, keyed, key_of) = (run.clone(), run, key.to_string());
        let asking = open && mode == Mode::Read;
        let press = div()
            .id(SharedString::from(format!("draft-press:{key}")))
            .when(!here, |press| press.cursor_pointer().on_click(cx.listener(move |this, _, window, cx| opens(this, Act::Open, window, cx))))
            .child(head);
        let card = band_frame(look, self.band_narrow(look))
            .id(SharedString::from(format!("card:{key}")))
            .track_focus(&spot.focus)
            .in_focus(|style| style.border_color(look.color(token::ACCENT)))
            .when(target && open, |card| card.border_color(look.color(token::ACCENT)))
            .on_mouse_down(MouseButton::Left, cx.listener({
                let focus = spot.focus.clone();
                move |this, _, window, cx| {
                    this.aim(&aim);
                    // A box inside the card takes the press first; the card takes it when nothing in it did.
                    if !focus.contains_focused(window, cx) {
                        window.focus(&focus, cx);
                    }
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                let boxed = this.shown.as_ref().and_then(|job| this.pages.get(job)).is_some_and(|page| page.cards.modes.contains_key(&key_of));
                if boxed {
                    return;
                }
                if let Some(act) = key_act(event.keystroke.key.as_str(), asking, true, !here) {
                    cx.stop_propagation();
                    keyed(this, act, window, cx);
                }
            }))
            .child(press)
            .child(screen)
            .children(self.text_it_replaces(ix, key, before, look, cx).map(|more| div().px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_3)).child(more)))
            // What he sent it back with, his notes on its words first, read as his.
            .children(words_said.map(|words| labelled(div().id(SharedString::from(format!("draft-said:{key}"))).px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_3)).child(quote(look, words)), Role::Group, "Your words")))
            .child(foot_box(look).child(inner))
            .children(judge_notes.map(|notes| div().px(look.length(token::SPACE_4)).pb(look.length(token::SPACE_3)).child(notes)));
        let card = self.menu_on(card, &spot, "Draft", spot.focus.clone(), Rc::new(teach_entries), self.teach_pick("words", text.to_string(), Some(at.clone())), cx);
        labelled(card, Role::Article, name).into_any_element()
    }

    /// Copy: the draft's Markdown on the clipboard, the text the Job is handed on his OK.
    pub(super) fn draft_copy_press(&self, key: &str, markdown: &str, look: &Look, cx: &Context<Self>) -> AnyElement {
        let copied = self.draft_copied(key);
        let said = if copied { "Copied" } else { "Copy" };
        let (held, words) = (key.to_string(), markdown.to_string());
        labelled(
            act(look, format!("copy:{key}"), said, Kind::Ghost, "", true)
                .tooltip(tip("Copy its Markdown"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    // The press is the button's alone, never the card's.
                    cx.stop_propagation();
                    this.draft_copy(&held, &words, cx)
                })),
            Role::Button,
            said,
        )
        .into_any_element()
    }

    /// What each act on a draft's card does: the answers it has always sent, now for the Band footer and its keys.
    fn draft_run(&self, ix: usize, id: &str, key: &str, title: &str, text: &str) -> Do {
        let (id, key, title, text) = (id.to_string(), key.to_string(), title.to_string(), text.to_string());
        Rc::new(move |this, act, window, cx| {
            let session = SessionId::carried(this.shown.clone().unwrap_or_default().to_string());
            let item = format!("draft:{id}");
            let answer = |words: Option<String>, extras: ipc::AnswerExtras| encoded(&AnswerWaiting { session_id: session.clone(), item_id: item.clone(), choice: words.is_none().then_some(0), text: words, mode: None, fixed: None, extras });
            match act {
                Act::Approve => this.settle(ix, key.clone(), Answer::Approved, "/sessions/waiting/answer", answer(None, Default::default()), window, cx),
                Act::Ask => this.ask_in_note(ix, &key, window, cx),
                Act::Send => {
                    let note = this.typed_in(&key, Mode::Note, cx).trim().to_string();
                    let extras = this.extras_of(&key, Mode::Note, cx);
                    // His notes on the draft's words, made where the review sheet read it, go back with his words.
                    if this.draft_sent_back_noted(ix, &key, &item, &note, extras.clone(), window, cx) {
                        return;
                    }
                    if !note.is_empty() {
                        this.settle(ix, key.clone(), Answer::SentBack(note.clone()), "/sessions/waiting/answer", answer(Some(note), extras), window, cx);
                    }
                }
                Act::Cancel => this.shut_band_note(ix, &key, window, cx),
                Act::Dismiss => {
                    let body = encoded(&DismissWaiting { session_id: session.clone(), item_id: item.clone(), reason: None, misread: false });
                    this.settle(ix, key.clone(), Answer::Withdrawn, "/sessions/waiting/dismiss", body, window, cx);
                }
                Act::Archive => this.archive_card(ix, &key, &format!("draft:{title}"), window, cx),
                Act::Open => this.open_draft_tab(&id, window, cx),
                Act::Edit => this.open_box(ix, &key, Mode::Edit, &text, window, cx),
                Act::Skip => {}
            }
        })
    }

    #[allow(clippy::too_many_arguments)]
    fn draft_footer(
        &self,
        ix: usize,
        key: &str,
        id: &str,
        kind: DraftKind,
        mode: Mode,
        text: &str,
        title: &str,
        target: bool,
        headed: bool,
        banded: bool,
        judge: Option<AnyElement>,
        copy: Option<AnyElement>,
        page: &Page,
        look: &Look,
        cx: &Context<Self>,
    ) -> AnyElement {
        let job = self.shown.clone().unwrap_or_default();
        let item = format!("draft:{id}");
        let (yes, change, back, no) = (target.then_some("\u{2325}\u{21b5}"), target.then_some("\u{2325}E"), target.then_some("\u{2325}R"), target.then_some("\u{2325}X"));
        let fixed = self.typed_in(key, Mode::Edit, cx);
        let note = self.typed_in(key, Mode::Note, cx);
        let word_withdraw = if kind == DraftKind::Workflow { "Dismiss" } else { "Withdraw" };
        let answer_body = {
            let (job, item) = (job.clone(), item.clone());
            move |choice: Option<u32>, words: Option<String>, fixed: Option<String>, extras: ipc::AnswerExtras| {
                encoded(&AnswerWaiting { session_id: SessionId::carried(job.to_string()), item_id: item.clone(), choice, text: words, mode: None, fixed, extras })
            }
        };
        let withdraw = {
            let (job, item) = (job.clone(), item.clone());
            move |reason: Option<String>| encoded(&DismissWaiting { session_id: SessionId::carried(job.to_string()), item_id: item.clone(), reason, misread: false })
        };
        {
            let editing = mode == Mode::Edit;
            let noting = mode == Mode::Note;
            let (approve_word, fix_word) = ("Approve", "Approve with fixes");
            let word_out = word_withdraw;
            let (k1, k2, k3, k4, k5) = (key.to_string(), key.to_string(), key.to_string(), key.to_string(), key.to_string());
            let (answer1, answer2, out1, out2) = (answer_body.clone(), answer_body.clone(), withdraw.clone(), withdraw.clone());
            let (edit_text, original) = (text.to_string(), text.to_string());
            let yes: Option<(String, super::keys::Run)> = if editing {
                (!fixed.trim().is_empty()).then(|| {
                    (
                        fix_word.to_string(),
                        Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| {
                            let words = this.typed_in(&k1, Mode::Edit, cx);
                            if words == original {
                                this.settle(ix, k1.clone(), Answer::Approved, "/sessions/waiting/answer", answer1(Some(0), None, None, Default::default()), window, cx);
                            } else {
                                this.settle(ix, k1.clone(), Answer::Fixed(words.clone()), "/sessions/waiting/answer", answer1(None, None, Some(words), Default::default()), window, cx);
                            }
                        }) as super::keys::Run,
                    )
                })
            } else if noting {
                None
            } else {
                Some((
                    approve_word.to_string(),
                    Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| {
                        this.settle(ix, k2.clone(), Answer::Approved, "/sessions/waiting/answer", answer2(Some(0), None, None, Default::default()), window, cx)
                    }) as super::keys::Run,
                ))
            };
            let change: Option<(String, super::keys::Run)> = (!noting && kind != DraftKind::Workflow && !editing).then(|| {
                ("Edit".to_string(), Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| this.open_box(ix, &k3, Mode::Edit, &edit_text, window, cx)) as super::keys::Run)
            });
            let send_back: Option<(String, super::keys::Run)> = (!editing && !noting && kind != DraftKind::Workflow).then(|| {
                ("Note".to_string(), Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| this.open_note(ix, &k4, "Note", window, cx)) as super::keys::Run)
            });
            let send_back = send_back.or_else(|| self.workflow_send_back_key(ix, key, text, cx));
            let no: Option<(String, super::keys::Run)> = (!editing).then(|| {
                let _ = &out2;
                (
                    word_out.to_string(),
                    Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| {
                        let reason = if noting { Some(this.typed_in(&k5, Mode::Note, cx).trim().to_string()).filter(|text| !text.is_empty()) } else { None };
                        let answer = if kind == DraftKind::Workflow { Answer::Dismissed } else { Answer::Withdrawn };
                        this.settle(ix, k5.clone(), answer, "/sessions/waiting/dismiss", out1(reason), window, cx)
                    }) as super::keys::Run,
                )
            });
            // `⌘Enter` in the open box: Approve with fixes from Draft text, Send back from Note (`DraftRow.tsx:309`).
            let commit: Option<super::keys::Run> = if editing {
                yes.as_ref().map(|(_, run)| run.clone())
            } else if noting {
                let (k6, answer3) = (key.to_string(), answer_body.clone());
                Some(Rc::new(move |this: &mut JobView, window: &mut gpui::Window, cx: &mut Context<JobView>| {
                    let words = this.typed_in(&k6, Mode::Note, cx).trim().to_string();
                    if !words.is_empty() {
                        let extras = this.extras_of(&k6, Mode::Note, cx);
                        this.settle(ix, k6.clone(), Answer::SentBack(words.clone()), "/sessions/waiting/answer", answer3(None, Some(words), None, extras), window, cx);
                    }
                }))
            } else {
                None
            };
            page.keys.commit(key, commit);
            let kind_word = match kind {
                DraftKind::Workflow => "Workflow",
                _ => "Draft",
            };
            // A draft drawn on the review sheet is that sheet's, and the card in the thread keeps its keys.
            if !headed {
                page.keys.set(key, Some(super::keys::Card { at: ix, kind: kind_word.into(), title: title.to_string(), yes, change, send_back, no }));
            }
        }
        // In the Band look the footer is the card's own, except the Edit box's row, which keeps Approve with fixes.
        if banded && mode != Mode::Edit {
            let paused = self.shown.as_ref().is_some_and(|job| self.paused(job, cx));
            let (page_key, draft_id, draft_title) = (key.to_string(), id.to_string(), title.to_string());
            let to_page = (mode == Mode::Read).then(|| {
                labelled(
                    button(look, SharedString::from(format!("to-page:{key}")), "Make it a Document", Tone::Ghost, false, None, !paused)
                        .when(paused, |button| button.tooltip(tip("Resume the Job first")))
                        .when(!paused, |button| button.on_click(cx.listener(move |this, _, window, cx| this.make_document(ix, page_key.clone(), &draft_id, &draft_title, window, cx)))),
                    Role::Button,
                    "Make it a Document",
                )
                .into_any_element()
            });
            let foot = Foot { ix, key: key.to_string(), asking: true, archivable: false, openable: ix != SHEET, editable: true, commit: false, route: "/sessions/waiting/answer", run: self.draft_run(ix, id, key, title, text) };
            return self.band_footer(&foot, judge.into_iter().chain(copy).chain(to_page).collect(), page, look, cx);
        }
        let key_s = key.to_string();
        let row = div().flex().flex_wrap().items_center().gap(look.length(token::SPACE_2));
        let button_at = |name: &'static str, tone: Tone, chip: Option<&'static str>, on: bool| {
            button(look, SharedString::from(format!("{name}:{key}")), name, tone, false, chip, on)
        };
        let row = match mode {
            Mode::Read => {
                let (approve_key, edit_key, note_key, out_key) = (key_s.clone(), key_s.clone(), key_s.clone(), key_s.clone());
                let (approve_body, out_body) = (answer_body.clone(), withdraw.clone());
                let edit_text = text.to_string();
                // Headed, the sheet's head holds Approve and Send back; the card keeps Edit and Withdraw.
                row.children((!headed).then(|| {
                    labelled(
                        button_at("Approve", Tone::Primary, yes, true).on_click(cx.listener(move |this, _, window, cx| {
                            this.settle(ix, approve_key.clone(), Answer::Approved, "/sessions/waiting/answer", approve_body(Some(0), None, None, Default::default()), window, cx)
                        })),
                        Role::Button,
                        "Approve",
                    )
                }))
                .when(kind != DraftKind::Workflow, |row| {
                    row.child(labelled(
                        button_at("Edit", Tone::Secondary, change, true)
                            .on_click(cx.listener(move |this, _, window, cx| this.open_box(ix, &edit_key, Mode::Edit, &edit_text, window, cx))),
                        Role::Button,
                        "Edit",
                    ))
                    .children((!headed).then(|| {
                        labelled(
                            button_at("Note", Tone::Secondary, back, true)
                                .on_click(cx.listener(move |this, _, window, cx| this.open_note(ix, &note_key, "Note", window, cx))),
                            Role::Button,
                            "Note",
                        )
                    }))
                })
                .children(self.workflow_send_back(ix, key, text, back, look, cx))
                .child(div().flex_1())
                .child(labelled(
                    super::acts::gated(button(look, SharedString::from(format!("withdraw:{key}")), word_withdraw, Tone::Secondary, false, no, true), self.off_shown(cx)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let answer = if kind == DraftKind::Workflow { Answer::Dismissed } else { Answer::Withdrawn };
                            this.settle(ix, out_key.clone(), answer, "/sessions/waiting/dismiss", out_body(None), window, cx)
                        },
                    )),
                    Role::Button,
                    word_withdraw,
                ))
            }
            Mode::Edit => {
                let blank = fixed.trim().is_empty();
                let (go_key, cancel_key) = (key_s.clone(), key_s.clone());
                let original = text.to_string();
                row.child(labelled(
                    button_at("Approve with fixes", Tone::Primary, yes, !blank).when(!blank, |b| {
                        b.on_click(cx.listener(move |this, _, window, cx| {
                            let words = this.typed_in(&go_key, Mode::Edit, cx);
                            if words == original {
                                this.settle(ix, go_key.clone(), Answer::Approved, "/sessions/waiting/answer", answer_body(Some(0), None, None, Default::default()), window, cx);
                            } else {
                                this.settle(ix, go_key.clone(), Answer::Fixed(words.clone()), "/sessions/waiting/answer", answer_body(None, None, Some(words), Default::default()), window, cx);
                            }
                        }))
                    }),
                    Role::Button,
                    "Approve with fixes",
                ))
                .child(labelled(
                    button_at("Cancel", Tone::Ghost, None, true).on_click(cx.listener(move |this, _, _, cx| this.close_box(ix, &cancel_key, cx))),
                    Role::Button,
                    "Cancel",
                ))
            }
            Mode::Note => {
                let blank = note.trim().is_empty();
                let (go_key, cancel_key, out_key) = (key_s.clone(), key_s.clone(), key_s.clone());
                row.child(labelled(
                    button_at("Send back", Tone::Primary, None, !blank).when(!blank, |b| {
                        b.on_click(cx.listener(move |this, _, window, cx| {
                            let words = this.typed_in(&go_key, Mode::Note, cx).trim().to_string();
                            let extras = this.extras_of(&go_key, Mode::Note, cx);
                            this.settle(ix, go_key.clone(), Answer::SentBack(words.clone()), "/sessions/waiting/answer", answer_body(None, Some(words), None, extras), window, cx);
                        }))
                    }),
                    Role::Button,
                    "Send back",
                ))
                .child(labelled(
                    button_at("Cancel", Tone::Ghost, None, true).on_click(cx.listener(move |this, _, _, cx| this.close_box(ix, &cancel_key, cx))),
                    Role::Button,
                    "Cancel",
                ))
                .child(div().flex_1())
                .child(labelled(
                    super::acts::gated(button(look, SharedString::from(format!("withdraw:{key}")), word_withdraw, Tone::Secondary, false, None, true), self.off_shown(cx)).on_click(cx.listener(
                        move |this, _, window, cx| {
                            let reason = this.typed_in(&out_key, Mode::Note, cx).trim().to_string();
                            let reason = (!reason.is_empty()).then_some(reason);
                            this.settle(ix, out_key.clone(), Answer::Withdrawn, "/sessions/waiting/dismiss", withdraw(reason), window, cx)
                        },
                    )),
                    Role::Button,
                    word_withdraw,
                ))
            }
        };
        labelled(super::acts::gated(row.id(SharedString::from(format!("answers:{key}"))), self.off_shown_to("/sessions/waiting/answer", cx)), Role::Toolbar, "Answers").into_any_element()
    }
}

/// Fleet keeps a sketch as an artifact of form `sketch` (`sketch_attachment`); an older ledger as kind `sketch`.
pub(super) fn drawn_in(attachments: &[ipc::Attachment], sketch: &str) -> Option<String> {
    attachments
        .iter()
        .find(|one| one.target == sketch && (one.kind == "sketch" || (one.kind == "artifact" && one.detail.get("form").map(String::as_str) == Some("sketch"))))?
        .detail
        .get("drawn")
        .cloned()
}

#[cfg(test)]
mod drawn_tests {
    use super::drawn_in;

    fn attachment(kind: &str, target: &str, detail: &[(&str, &str)]) -> ipc::Attachment {
        let at = ipc::Instant::carried("2026-11-09T13:00:00Z");
        ipc::Attachment {
            kind: kind.into(),
            manifest_id: None,
            target: target.into(),
            state: ipc::AttachmentState::Standing,
            detail: detail.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect(),
            since: at.clone(),
            changed_at: at,
        }
    }

    #[test]
    fn a_sketch_kept_as_an_artifact_gives_its_drawn_to_the_answer() {
        let ledger = [
            attachment("artifact", "sketch:Flow", &[("form", "page"), ("drawn", "wrong")]),
            attachment("artifact", "sketch:Flow", &[("form", "sketch"), ("drawn", "d2")]),
        ];
        assert_eq!(drawn_in(&ledger, "sketch:Flow").as_deref(), Some("d2"));
        assert_eq!(drawn_in(&[attachment("sketch", "sketch:Old", &[("drawn", "d1")])], "sketch:Old").as_deref(), Some("d1"));
        assert_eq!(drawn_in(&ledger, "sketch:Other"), None);
    }
}

#[cfg(test)]
mod window_row_tests {
    use super::super::parts_fold::{redraw, rooted_job_with};
    use super::super::row_tabs::RowKind;
    use crate::mock_parts::JOB;
    use gpui::{px, Modifiers, Role};

    const URL: &str = "http://localhost:5173/?walk=orders";
    const SAYS: &str = "Open window Orders page";

    /// The walk his note came from: a thread row he pressed opened nothing (28 Nov). A press on a walk's row opens it as
    /// the walk's row in Now and in the Walks tab does: a page's walk comes forward in its tab.
    #[gpui::test]
    fn a_press_on_a_walks_thread_row_opens_the_walk(cx: &mut gpui::TestAppContext) {
        let (view, cx) = rooted_job_with(
            cx,
            "artifact-folds",
            JOB,
            gpui::size(px(1400.), px(6000.)),
            |jobs| {
                let job = jobs.iter_mut().find(|one| one.id.as_str() == JOB).expect("the folds' Job");
                let shown = format!(r#"{{"kind":"artifact","target":"{URL}","state":"standing","detail":{{"form":"window","title":"Orders page"}},"since":"2026-11-28T03:21:27Z","changed_at":"2026-11-28T03:21:27Z"}}"#);
                job.attachments.push(ipc::decode::<ipc::Attachment>("window", shown.as_bytes()).expect("the window decodes"));
                let owed = format!(r#"{{"id":"walk:{URL}","text":"Orders page","since":"2026-11-28T03:21:27Z","source":"walk","act":{{"kind":"walk","target":"{URL}"}}}}"#);
                job.waiting_for.push(ipc::decode::<ipc::WaitingItem>("walk item", owed.as_bytes()).expect("the walk item decodes"));
            },
            |threads| {
                let thread = threads.get_mut(JOB).expect("the folds' thread");
                let row = format!(r#"{{"kind":"row","row":{{"kind":"window","id":"win-1","at":"2026-11-28T03:21:27Z","title":"Orders page","url":"{URL}"}}}}"#);
                thread.items.push(ipc::decode::<ipc::ThreadItem>("window row", row.as_bytes()).expect("the row decodes"));
            },
        );
        // Owed, the walk's tab arrives behind the one in front, not yet seen.
        let seen = |view: &gpui::Entity<super::JobView>, cx: &mut gpui::VisualTestContext| {
            view.read_with(cx, |view, _| view.row_tab_list(JOB).into_iter().find(|tab| tab.kind == RowKind::Walk && tab.key == URL).map(|tab| tab.seen))
        };
        assert_eq!(seen(&view, cx), Some(false), "the owed walk arrived behind");
        let at = cx.update(|window, cx| cx.global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), Role::Button, SAYS).map(|row| row.bounds.center()));
        let at = at.expect("the walk's row is a button");
        cx.simulate_click(at, Modifiers::none());
        redraw(cx);
        assert_eq!(seen(&view, cx), Some(true), "the press brought the walk's tab to the front");
    }
}
