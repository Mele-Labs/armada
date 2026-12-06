//! One piece of [`LiveText`]'s words drawn: its marks without their markers, the selection, what an input method is
//! composing, and the presses and drags that put the caret in it. The piece the caret is in takes what the keyboard and an
//! input method type. The caret is drawn over the page by [`super::Caret`].

use std::ops::Range;

use gpui::{
    point, App, Bounds, CursorStyle, DispatchPhase, Element, ElementId, ElementInputHandler, Entity, FontStyle, FontWeight, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, SharedString, StrikethroughStyle, StyledText, TextLayout, TextRun, UnderlineStyle, Window,
};

use super::inline::{Inline, Marks};
use super::LiveText;
use crate::job_view::blocks::selectable::{quads, Laid};
use crate::job_view::sketch_card::mixed;
use crate::look::{token, Look};

/// What stands in for an empty piece, so it has a line to put the caret on.
const EMPTY: &str = "\u{200b}";

pub(in crate::job_view::blocks) struct LivePiece {
    editor: Entity<LiveText>,
    key: String,
    look: Look,
    highlights: Vec<(Range<usize>, Hsla)>,
    laid: Option<Laid>,
    reach: Point<Pixels>,
    styled: Option<StyledText>,
}

impl LivePiece {
    /// The piece `key` of `editor`, with `highlights` (notes and what find found) on its drawn words, and where it was
    /// laid out told to `laid`.
    pub(in crate::job_view::blocks) fn new(editor: Entity<LiveText>, key: impl Into<String>, look: &Look, highlights: Vec<(Range<usize>, Hsla)>, laid: Option<Laid>) -> Self {
        LivePiece { editor, key: key.into(), look: look.clone(), highlights, laid, reach: Point::default(), styled: None }
    }

    /// How far round the words a press still lands on them: a table cell's padding.
    pub(in crate::job_view::blocks) fn reach(mut self, reach: Point<Pixels>) -> Self {
        self.reach = reach;
        self
    }
}

/// Where the caret or a selection at `index` stands: before a character that opens a wrapped line, at that line's start,
/// not the end of the line before it, where the layout puts the index. Before a line break it stays where it is.
pub(super) fn start_of(layout: &TextLayout, text: &str, index: usize) -> Option<Point<Pixels>> {
    let at = layout.position_for_index(index)?;
    let next = text.get(index..).and_then(|rest| rest.chars().next()).filter(|one| *one != '\n').map(|one| index + one.len_utf8());
    match next.and_then(|next| layout.position_for_index(next)) {
        Some(after) if after.y > at.y => Some(point(layout.bounds().left(), after.y)),
        _ => Some(at),
    }
}

/// `runs` with a run of `len` bytes put in at byte `at`, drawn as the run it falls in and underlined: what an input
/// method is composing.
fn composed(runs: Vec<TextRun>, at: usize, len: usize, base: &TextRun, look: &Look) -> Vec<TextRun> {
    let mut out = Vec::with_capacity(runs.len() + 2);
    let mut start = 0;
    let mut put = false;
    for run in runs {
        let end = start + run.len;
        if !put && at <= end {
            let (before, after) = (at - start, end - at);
            if before > 0 {
                out.push(TextRun { len: before, ..run.clone() });
            }
            put = true;
            out.push(TextRun { len, underline: Some(UnderlineStyle { thickness: look.length(token::BORDER_WIDTH), color: Some(run.color), wavy: false }), ..run.clone() });
            if after > 0 {
                out.push(TextRun { len: after, ..run });
            }
        } else {
            out.push(run);
        }
        start = end;
    }
    if !put {
        out.push(TextRun { len, underline: Some(UnderlineStyle { thickness: look.length(token::BORDER_WIDTH), color: Some(base.color), wavy: false }), ..base.clone() });
    }
    out
}

/// A run for each stretch of characters drawn alike.
pub(in crate::job_view::blocks) fn runs(line: &Inline, base: &TextRun, look: &Look, highlights: &[(Range<usize>, Hsla)]) -> Vec<TextRun> {
    let mono = crate::job_view::rows::mono(look);
    let accent = look.color(token::ACCENT);
    let mut out: Vec<TextRun> = Vec::new();
    let mut last = None;
    for (index, one) in line.chars.iter().enumerate() {
        let atom = line.atom_of(index).is_some();
        let lit = highlights.iter().rev().find(|(range, _)| range.start <= one.at && one.at < range.end).map(|(_, ink)| *ink);
        let drawn = (one.marks, atom, lit);
        let len = one.one.len_utf8();
        if last == Some(drawn) {
            if let Some(run) = out.last_mut() {
                run.len += len;
                continue;
            }
        }
        last = Some(drawn);
        let mut run = base.clone();
        run.len = len;
        let marks = one.marks;
        if marks.has(Marks::BOLD) {
            run.font.weight = FontWeight(look.number(token::WEIGHT_HEADING));
        }
        if marks.has(Marks::ITALIC) {
            run.font.style = FontStyle::Italic;
        }
        if marks.has(Marks::CODE) {
            run.font.family = mono.clone();
            // As the page's TextView draws inline code, from the theme's accent, which is this token.
            run.background_color = Some(look.color(token::BG_HOVER));
        }
        if marks.has(Marks::STRIKE) {
            run.strikethrough = Some(StrikethroughStyle { thickness: look.length(token::BORDER_WIDTH), color: Some(run.color) });
        }
        if marks.has(Marks::LINK) {
            run.color = accent;
            if atom {
                run.background_color = Some(mixed(look, token::ACCENT, 0.12));
            } else {
                run.underline = Some(UnderlineStyle { thickness: look.length(token::BORDER_WIDTH), color: Some(accent.opacity(0.5)), wavy: false });
            }
        }
        if let Some(ink) = lit {
            run.background_color = Some(ink);
        }
        out.push(run);
    }
    out
}

impl IntoElement for LivePiece {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for LivePiece {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        Some(ElementId::Name(SharedString::from(format!("live-piece:{}:{}", self.editor.entity_id(), self.key))))
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, global_id: Option<&GlobalElementId>, inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let base = window.text_style().to_run(0);
        let editor = self.editor.read(cx);
        let mut line = editor.pieces().iter().find(|piece| piece.key == self.key).map(|piece| piece.line.clone()).unwrap_or_default();
        let here = editor.pieces().get(editor.caret.piece).is_some_and(|piece| piece.key == self.key);
        // Spaces he typed at its end, which the Markdown holds only once words follow them.
        let trailing = if here { editor.trailing.clone() } else { String::new() };
        let composing = editor.composing.clone().filter(|_| here).filter(|words| !words.is_empty());
        let styled = if line.text.is_empty() && trailing.is_empty() && composing.is_none() {
            let mut run = base;
            run.len = EMPTY.len();
            StyledText::new(EMPTY).with_runs(vec![run])
        } else {
            let mut runs = runs(&line, &base, &self.look, &self.highlights);
            let at = (editor.caret.at + trailing.len()).min(line.text.len() + trailing.len());
            if !trailing.is_empty() {
                let mut run = base.clone();
                run.len = trailing.len();
                runs.push(run);
                line.text.push_str(&trailing);
            }
            if let Some(words) = composing {
                runs = composed(runs, at, words.len(), &base, &self.look);
                line.text.insert_str(at, &words);
            }
            StyledText::new(line.text).with_runs(runs)
        };
        let styled = self.styled.insert(styled);
        let (layout, ()) = styled.request_layout(global_id, inspector_id, window, cx);
        (layout, ())
    }

    fn prepaint(&mut self, global_id: Option<&GlobalElementId>, inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), window: &mut Window, cx: &mut App) -> Hitbox {
        let reached = Bounds::from_corners(bounds.origin - self.reach, bounds.bottom_right() + self.reach);
        let Some(styled) = self.styled.as_mut() else { return window.insert_hitbox(reached, HitboxBehavior::Normal) };
        styled.prepaint(global_id, inspector_id, bounds, &mut (), window, cx);
        let layout = styled.layout().clone();
        if let Some(laid) = &self.laid {
            let size = window.text_style().font_size.to_pixels(window.rem_size());
            laid.set((bounds, size, layout.line_height()));
        }
        self.editor.read(cx).laid.borrow_mut().insert(self.key.clone(), layout);
        window.insert_hitbox(reached, HitboxBehavior::Normal)
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, _: &mut (), hitbox: &mut Hitbox, window: &mut Window, cx: &mut App) {
        let Some(styled) = self.styled.as_ref() else { return };
        let layout = styled.layout().clone();
        let editor = self.editor.read(cx);
        let focused = editor.focus.is_focused(window);
        let here = editor.pieces().get(editor.caret.piece).is_some_and(|piece| piece.key == self.key);
        // The caret's piece's words, where it holds a selection to draw.
        let text = if here && editor.selected().is_some() { editor.pieces().get(editor.caret.piece).map(|piece| piece.line.text.clone()).unwrap_or_default() } else { String::new() };
        let (selected, focus) = (editor.selected(), editor.focus.clone());
        let _ = layout.paint_background(window, cx);
        if focused && here {
            if let Some(range) = selected.clone() {
                let ink = gpui_base::Theme::global(cx).tokens.colors.selection;
                if let (Some(start), Some(end)) = (start_of(&layout, &text, range.start), layout.position_for_index(range.end)) {
                    for one in quads(start, end, layout.bounds(), layout.line_height()) {
                        window.paint_quad(gpui::fill(one, ink));
                    }
                }
            }
        }
        let _ = layout.paint_foreground(window, cx);
        if focused && here {
            window.handle_input(&focus, ElementInputHandler::new(bounds, self.editor.clone()), cx);
        }
        window.set_cursor_style(CursorStyle::IBeam, hitbox);

        let (editor, key) = (self.editor.clone(), self.key.clone());
        window.on_mouse_event({
            let (hitbox, layout, editor, key) = (hitbox.clone(), layout.clone(), editor.clone(), key.clone());
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left || !hitbox.is_hovered(window) {
                    return;
                }
                let at = layout.index_for_position(event.position).unwrap_or_else(|nearest| nearest);
                editor.update(cx, |editor, cx| editor.press(&key, at, event.modifiers.shift, event.click_count, window, cx));
                cx.stop_propagation();
            }
        });
        window.on_mouse_event({
            let (layout, editor, key) = (layout.clone(), editor.clone(), key.clone());
            move |event: &MouseMoveEvent, phase, _, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left) || !editor.read(cx).dragging {
                    return;
                }
                let at = layout.index_for_position(event.position).unwrap_or_else(|nearest| nearest);
                editor.update(cx, |editor, cx| editor.drag_to(&key, at, cx));
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && editor.read(cx).dragging {
                editor.update(cx, |editor, _| editor.release());
            }
        });
    }
}
