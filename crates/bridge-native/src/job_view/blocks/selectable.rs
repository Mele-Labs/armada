//! Plain words that take part in the window's selection, as a text view's do, drawn with their marks: what find found
//! and the notes on them. A table's cells, a code block, a callout's title and a take's title are drawn so, so words he
//! selects in them bring Comment and Request change as prose does.
//!
//! gpui-base's `SelectableText` draws no marks, so this is that element with a `StyledText` of our own, and a cell that
//! is told where the words were laid out and the size of their type, as a text view's probe is.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use gpui::{App, BorderStyle, Bounds, Corners, CursorStyle, DispatchPhase, Edges, Element, ElementId, GlobalElementId, Hitbox, HitboxBehavior, Hsla, InspectorElementId, IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseUpEvent, PaintQuad, Pixels, Point, SharedString, StyledText, Window};
use gpui_base::{TextSelectionHandle, TextSelectionRegistration, TextSelectionRun};

use super::live::inline::Inline;
use super::live::inline_runs;
use crate::look::Look;

/// Where a run of words was laid out in the window, the size of its type and the height of its lines.
pub(super) type Laid = Rc<Cell<(Bounds<Pixels>, Pixels, Pixels)>>;

pub(super) struct Selectable {
    id: ElementId,
    text: SharedString,
    styled: StyledText,
    laid: Laid,
    order: u64,
    reach: Point<Pixels>,
    /// Words drawn with inline markdown's marks: their characters, the look and what is marked on them. The runs are
    /// made when the words are laid out, from the type they stand in.
    inline: Option<(Inline, Look, Vec<(Range<usize>, Hsla)>)>,
    /// Whether the words take part in the window's selection.
    selectable: bool,
    /// Where each link stands in the words, in bytes, and where it goes.
    links: Vec<(Range<usize>, String)>,
    /// What a press on a link does with its address.
    on_link: Option<Rc<dyn Fn(&str, &mut Window, &mut App)>>,
}

/// How far a press may move before it is a drag, which selects, and no longer a press on a link.
const STILL: Pixels = gpui::px(4.);

impl Selectable {
    /// `order` is the words' place in the window's reading order: a drag selects what lies between its ends in it.
    pub(super) fn new(id: impl Into<ElementId>, styled: StyledText, text: SharedString, laid: Laid, order: u64) -> Self {
        Selectable { id: id.into(), text, styled, laid, order, reach: Point::default(), inline: None, selectable: true, links: Vec::new(), on_link: None }
    }

    /// How far round the words a press or a drag still lands on them: a table cell's padding, so a drag that starts
    /// beside a cell's words selects from them and not from whatever words come before it on the page.
    pub(super) fn reach(mut self, reach: Point<Pixels>) -> Self {
        self.reach = reach;
        self
    }

    /// The words drawn with the marks of `line`, the inline markdown they were read from, and `highlights` over them.
    pub(super) fn inline(mut self, line: Inline, look: Look, highlights: Vec<(Range<usize>, Hsla)>) -> Self {
        // A link's characters are those the line reads as one span, each carrying the span's place.
        let mut links: Vec<(Range<usize>, String)> = Vec::new();
        for (index, one) in line.chars.iter().enumerate() {
            let Some(url) = one.link.and_then(|span| line.spans.get(span)).and_then(|span| span.url.clone()) else { continue };
            let end = one.at + one.one.len_utf8();
            match links.last_mut() {
                Some((range, _)) if range.end == one.at && index > 0 && line.chars[index - 1].link == one.link => range.end = end,
                _ => links.push((one.at..end, url)),
            }
        }
        self.links = links;
        self.inline = Some((line, look, highlights));
        self
    }

    /// A press on a link, with its address. A drag that starts on one still selects.
    pub(super) fn on_link(mut self, press: impl Fn(&str, &mut Window, &mut App) + 'static) -> Self {
        self.on_link = Some(Rc::new(press));
        self
    }

    /// The words are drawn but not selected: where the page has not told where they stand in reading order.
    pub(super) fn unselectable(mut self) -> Self {
        self.selectable = false;
        self
    }
}

/// The first of a page's places in the window's reading order. Text views are numbered from one as they are painted,
/// which a run of our own cannot join, so each page's words take numbers of their own far above them: a drag inside a
/// table selects the cells between its ends and no text view.
pub(super) fn first_order() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    (1 << 40) + NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed) * (1 << 20)
}

/// The boxes a selection from `start` to `end` fills: the rest of the first line, the lines between, the start of the last.
pub(super) fn quads(start: Point<Pixels>, end: Point<Pixels>, bounds: Bounds<Pixels>, line: Pixels) -> Vec<Bounds<Pixels>> {
    if start.y == end.y {
        return vec![Bounds::from_corners(start, Point::new(end.x, end.y + line))];
    }
    let mut all = vec![Bounds::from_corners(start, Point::new(bounds.right(), start.y + line))];
    if end.y > start.y + line {
        all.push(Bounds::from_corners(Point::new(bounds.left(), start.y + line), Point::new(bounds.right(), end.y)));
    }
    all.push(Bounds::from_corners(Point::new(bounds.left(), end.y), Point::new(end.x, end.y + line)));
    all
}

impl IntoElement for Selectable {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Selectable {
    type RequestLayoutState = TextSelectionHandle;
    type PrepaintState = (Hitbox, Vec<Hitbox>);

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, global_id: Option<&GlobalElementId>, inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let text = self.text.clone();
        let handle = window.with_element_state(global_id.expect("the words have an id"), |kept: Option<TextSelectionHandle>, _| {
            let handle = kept.unwrap_or_else(|| TextSelectionHandle::new(text, cx));
            (handle.clone(), handle)
        });
        if let Some((line, look, highlights)) = &self.inline {
            let base = window.text_style().to_run(0);
            self.styled = StyledText::new(self.text.clone()).with_runs(inline_runs(line, &base, look, highlights));
        }
        let (layout, ()) = self.styled.request_layout(global_id, inspector_id, window, cx);
        (layout, handle)
    }

    fn prepaint(&mut self, global_id: Option<&GlobalElementId>, inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, handle: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) -> Self::PrepaintState {
        self.styled.prepaint(global_id, inspector_id, bounds, &mut (), window, cx);
        let size = window.text_style().font_size.to_pixels(window.rem_size());
        self.laid.set((bounds, size, self.styled.layout().line_height()));
        let reached = Bounds::from_corners(bounds.origin - self.reach, bounds.bottom_right() + self.reach);
        let hitbox = window.insert_hitbox(reached, HitboxBehavior::Normal);
        if self.selectable {
            let registration = TextSelectionRegistration::new(hitbox.clone(), reached).with_document_order(self.order).with_text_bounds(vec![bounds]).with_rendered_element(handle, window, cx);
            handle.register(registration, window, cx);
        }
        // Over each link the pointer is a hand.
        let layout = self.styled.layout().clone();
        let links = match self.on_link {
            Some(_) => self
                .links
                .iter()
                .filter_map(|(range, _)| Some((layout.position_for_index(range.start)?, layout.position_for_index(range.end)?)))
                .flat_map(|(start, end)| quads(start, end, layout.bounds(), layout.line_height()))
                .map(|one| window.insert_hitbox(one, HitboxBehavior::Normal))
                .collect(),
            None => Vec::new(),
        };
        (hitbox, links)
    }

    fn paint(&mut self, global_id: Option<&GlobalElementId>, inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, handle: &mut Self::RequestLayoutState, (hitbox, links): &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        let layout = self.styled.layout().clone();
        let projection = handle.update_runs(&[TextSelectionRun::new(self.text.clone(), layout.clone(), bounds).with_document_order(self.order)], cx);
        let ink = gpui_base::Theme::global(cx).tokens.colors.selection;
        for range in projection.ranges().iter().flatten().cloned() {
            let Range { start, end } = range;
            let (Some(start), Some(end)) = (layout.position_for_index(start), layout.position_for_index(end)) else { continue };
            for one in quads(start, end, layout.bounds(), layout.line_height()) {
                window.paint_quad(PaintQuad { bounds: one, background: ink.into(), corner_radii: Corners::default(), border_widths: Edges::default(), border_color: gpui::transparent_black(), border_style: BorderStyle::default() });
            }
        }
        self.styled.paint(global_id, inspector_id, bounds, &mut (), &mut (), window, cx);
        self.press_on_links(global_id, hitbox, links, window);
    }
}

impl Selectable {
    /// A press that goes down and comes up on the same link, without moving, follows it. It is heard before the
    /// selection hears it and leaves it be, so a drag from a link, or a press anywhere else in the words, is the
    /// selection's as before.
    fn press_on_links(&self, global_id: Option<&GlobalElementId>, hitbox: &Hitbox, links: &[Hitbox], window: &mut Window) {
        let Some(follow) = self.on_link.clone().filter(|_| !self.links.is_empty()) else { return };
        let layout = self.styled.layout().clone();
        for one in links {
            window.set_cursor_style(CursorStyle::PointingHand, one);
        }
        let down: Rc<Cell<Option<Point<Pixels>>>> = window.with_element_state(global_id.expect("the words have an id"), |kept: Option<Rc<Cell<Option<Point<Pixels>>>>>, _| {
            let held = kept.unwrap_or_default();
            (held.clone(), held)
        });
        let address = {
            let (links, layout) = (self.links.clone(), layout);
            move |at: Point<Pixels>| layout.index_for_position(at).ok().and_then(|index| links.iter().find(|(range, _)| range.contains(&index)).map(|(_, url)| url.clone()))
        };
        window.on_mouse_event({
            let (down, hitbox, address) = (down.clone(), hitbox.clone(), address.clone());
            move |event: &MouseDownEvent, phase, window, _| {
                if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                    down.set(hitbox.is_hovered(window).then(|| address(event.position).map(|_| event.position)).flatten());
                }
            }
        });
        window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
            if phase != DispatchPhase::Capture || event.button != MouseButton::Left {
                return;
            }
            let Some(started) = down.take() else { return };
            let still = (event.position.x - started.x).abs() <= STILL && (event.position.y - started.y).abs() <= STILL;
            if let Some(url) = address(event.position).filter(|_| still) {
                follow(&url, window, cx);
            }
        });
    }
}
