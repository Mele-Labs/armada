//! Where blocks go: the scrolling column, each top-level block in a row with its notes beside it, and the grids, stacks
//! and surfaces a Job lays blocks out with.

use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, Context, Pixels, Role, SharedString};
use ipc::blocks::{Align, Block, BlockBody, BlockDocument, Direction, ProseSize, Surface, MOST_COLUMNS};

use super::theme::{hue, Shape};
use super::{BlockPage, Room};
use crate::job_view::sketch_card::mixed;
use crate::labels::labelled;
use crate::look::{token, Look};

/// The key the column's own width is kept under, beside the blocks'.
pub(super) const COLUMN: &str = "~column";

/// The widest the words stand.
pub(super) fn column_most(look: &Look) -> Pixels {
    look.length(token::SPACE_12) * 15.
}

/// The notes' gutter.
pub(super) fn gutter_width(look: &Look) -> Pixels {
    look.length(token::SPACE_12) * 5.
}

impl BlockPage {
    /// The page that scrolls: the header, then each top-level block in a row with the notes on it at its right.
    pub(super) fn column(&self, document: &Rc<BlockDocument>, shape: &Rc<Shape>, room: Room, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let gutter = room != Room::Narrow;
        let mut rows: Vec<AnyElement> = Vec::new();
        let measure = self.bounds.get(COLUMN).cloned();
        // The requests he holds stand at the top of the notes, or under the header where the notes stand under the words.
        // A draft's notes go with his Ask for changes, so it has no Send of its own, and the sheet's head is its title.
        let noted = self.place == super::Place::Noted;
        let requests = if noted { None } else { self.requests(shape, cx) };
        let (side, under) = if gutter { (requests, None) } else { (None, requests) };
        let header = if noted { div().into_any_element() } else { self.header(document, shape, cx) };
        rows.push(self.row("~header", header, side, px(0.), shape, room, measure, cx));
        rows.extend(under.map(|send| div().flex().pt(look.length(token::SPACE_4)).child(send).into_any_element()));
        let lead = document.blocks.first().filter(|first| matches!(first.body, BlockBody::Prose { size: ProseSize::Lead, .. }));
        let mut rest: &[Block] = &document.blocks;
        if let Some(lead) = lead {
            rows.push(self.block_row(lead, shape, room, look.length(token::SPACE_4), cx));
            rest = &document.blocks[1..];
        }
        if let Some(changes) = self.changes(document, shape, cx) {
            rows.push(self.row("~changes", changes, None, shape.gap() + look.length(token::SPACE_2), shape, room, None, cx));
        }
        for (at, block) in rest.iter().enumerate() {
            let above = match &block.body {
                // A draft's words start at the top of the sheet's detail, under its own head.
                _ if at == 0 && self.place == super::Place::Noted => px(0.),
                BlockBody::Heading { level: 2, .. } => shape.section(),
                _ if at == 0 => shape.gap() + look.length(token::SPACE_4),
                _ => shape.gap(),
            };
            rows.push(self.block_row(block, shape, room, above, cx));
        }
        div()
            .id(SharedString::from(format!("blocks-scroll:{}", self.page)))
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            // The contents follow the words, so the section he is in is marked as he scrolls.
            .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
            .child(
                div()
                    .relative()
                    .w_full()
                    // The words and the notes stand in the middle of the pane.
                    .max_w(column_most(look) + gutter_width(look) + look.length(token::SPACE_8) * 3.)
                    .mx_auto()
                    .flex()
                    .flex_col()
                    .px(look.length(if room == Room::Narrow { token::SPACE_4 } else { token::SPACE_8 }))
                    .pt(look.length(token::SPACE_8))
                    .pb(look.length(token::SPACE_12) * 3.)
                    .children(rows)
                    .children((room != Room::Narrow).then(|| self.margin(shape, cx)).flatten())
                    .children(self.selection_float(shape, cx))
                    .child(self.margin_probe(cx)),
            )
            .into_any_element()
    }

    /// One top-level block in its row, its notes beside it, or under it in a narrow pane.
    fn block_row(&self, block: &Block, shape: &Rc<Shape>, room: Room, above: Pixels, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let width = self.bounds.get(COLUMN).map(|cell| cell.get().size.width).unwrap_or_default();
        let id = super::key_of(block);
        let drawn = self.block(block, shape, room, width, cx);
        let ruled = shape.dividers && !matches!(block.body, BlockBody::Heading { .. });
        let drawn = if ruled { div().w_full().pt(above).border_t(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)).child(drawn).into_any_element() } else { drawn };
        match room {
            Room::Narrow => {
                let mut notes = self.notes_of(block, shape, cx);
                notes.extend(self.writing_under(&super::notes::ids_in(block), shape));
                let under = (!notes.is_empty()).then(|| div().flex().flex_col().gap(look.length(token::SPACE_2)).pt(look.length(token::SPACE_3)).children(notes));
                self.row(&id, div().flex().flex_col().child(drawn).children(under).into_any_element(), None, above, shape, room, None, cx)
            }
            // Beside the words, the notes stand in the margin over the sheet.
            _ => self.row(&id, drawn, None, above, shape, room, None, cx),
        }
    }

    /// A row of the page: the words at the left, at most the column's width, and the gutter at the right.
    #[allow(clippy::too_many_arguments)]
    fn row(&self, key: &str, words: AnyElement, side: Option<AnyElement>, above: Pixels, shape: &Rc<Shape>, room: Room, measure: Option<Rc<std::cell::Cell<gpui::Bounds<Pixels>>>>, _cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let probe = measure.map(|cell| gpui::canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
        let words = div().relative().flex_1().min_w_0().max_w(column_most(look)).child(words).children(probe);
        let row = div().id(SharedString::from(format!("blocks-row:{key}"))).flex().items_start().gap(look.length(token::SPACE_8)).mt(above).child(words);
        if room == Room::Narrow {
            return row.into_any_element();
        }
        // The notes hang from the top of their row and take none of its height, so the words keep their own spacing.
        let side = side.map(|side| div().absolute().top_0().left_0().w_full().flex().child(side));
        row.child(div().relative().flex_none().w(gutter_width(look)).children(side)).into_any_element()
    }

    /// One block, on its surface, its bounds kept so a note stands level with it and a link scrolls to it.
    pub(super) fn block(&self, block: &Block, shape: &Rc<Shape>, room: Room, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let id = super::key_of(block);
        let drawn = match &block.body {
            BlockBody::Prose { size, .. } => self.prose(&id, *size, shape, cx),
            BlockBody::Heading { text, level } => self.heading(&id, text, *level, shape),
            BlockBody::List { items, ordered } => self.list(&id, items, *ordered, shape, cx),
            BlockBody::Callout { title, .. } => self.callout(&id, title.as_deref(), block.tone, shape, cx),
            BlockBody::Quote { cite, .. } => self.quote(&id, cite.as_deref(), shape, cx),
            BlockBody::Code { text, lang, run } => self.code(&id, text, lang.as_deref(), *run, shape, cx),
            BlockBody::Table { columns, rows } => self.table(&id, columns, rows, shape),
            BlockBody::Chart { spec, graph } => self.chart(&id, spec.as_ref(), graph.as_deref(), shape),
            BlockBody::Takes { question, takes } => self.takes(&id, question, takes, shape, room, cx),
            BlockBody::Pr { refers, snapshot } => self.pull_card(&id, refers.pr, snapshot.as_ref(), shape, cx),
            BlockBody::Job { refers, snapshot } => self.job_card(&id, &refers.job, snapshot.as_ref(), shape, cx),
            BlockBody::Grid { cols, gap, blocks } => self.grid(*cols, *gap, blocks, shape, room, width, cx),
            BlockBody::Stack { direction, gap, align, blocks } => self.stack(*direction, *gap, *align, blocks, shape, room, width, cx),
            BlockBody::Markdown { .. } => self.markdown(&id, shape, room, width, cx),
        };
        let drawn = match (block.surface, &block.body) {
            // A callout is its own tint; the rest sit on the surface they name.
            (_, BlockBody::Callout { .. }) | (None | Some(Surface::Flat), _) => drawn,
            (Some(surface), _) => {
                let ground = match surface {
                    Surface::Card => look.color(token::BG_RAISED),
                    Surface::Sunken => look.color(token::BG_SUNKEN),
                    Surface::Tint => mixed(look, block.tone.map_or(token::ACCENT, hue), 0.1),
                    Surface::Flat => look.color(token::BG_BASE),
                };
                let edge = match (surface, block.tone) {
                    (Surface::Tint, Some(tone)) => look.color(hue(tone)).opacity(0.3),
                    (Surface::Sunken, _) => look.color(token::BORDER_SUBTLE).opacity(0.),
                    _ => look.color(token::BORDER_SUBTLE),
                };
                div().w_full().p(look.length(token::SPACE_4)).rounded(shape.corner()).bg(ground).border(look.length(token::BORDER_WIDTH)).border_color(edge).child(drawn).into_any_element()
            }
        };
        let kept = self.bounds.get(&id).cloned();
        let probe = kept.map(|cell| gpui::canvas(move |bounds, _, _| cell.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full());
        div().relative().w_full().min_w_0().child(drawn).children(probe).into_any_element()
    }

    /// Blocks on a grid of `cols` columns, each taking its span; one column where the column is narrow.
    #[allow(clippy::too_many_arguments)]
    fn grid(&self, cols: u8, gap: Option<ipc::blocks::Gap>, blocks: &[Block], shape: &Rc<Shape>, room: Room, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let gap = shape.named_gap(gap);
        let cols = cols.clamp(1, MOST_COLUMNS);
        let narrow = room == Room::Narrow || (width > px(0.) && width < look.length(token::SPACE_12) * 8.);
        if narrow || width <= px(0.) {
            return div().flex().flex_col().gap(gap).children(blocks.iter().map(|block| self.block(block, shape, room, width, cx))).into_any_element();
        }
        let unit = (width - gap * f32::from(cols - 1)) / f32::from(cols);
        let mut lines: Vec<Vec<(u8, &Block)>> = Vec::new();
        let mut taken = 0u8;
        for block in blocks {
            let span = block.span.unwrap_or(cols).clamp(1, cols);
            if lines.is_empty() || taken + span > cols {
                lines.push(Vec::new());
                taken = 0;
            }
            taken += span;
            if let Some(line) = lines.last_mut() {
                line.push((span, block));
            }
        }
        let lines = lines.into_iter().map(|line| {
            div().flex().items_stretch().gap(gap).children(line.into_iter().map(|(span, block)| {
                let wide = unit * f32::from(span) + gap * f32::from(span - 1);
                div().flex_none().w(wide).flex().child(self.block(block, shape, room, wide, cx))
            }))
        });
        div().flex().flex_col().gap(gap).children(lines).into_any_element()
    }

    /// Blocks in a column or a row.
    #[allow(clippy::too_many_arguments)]
    fn stack(&self, direction: Direction, gap: Option<ipc::blocks::Gap>, align: Option<Align>, blocks: &[Block], shape: &Rc<Shape>, room: Room, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let gap = shape.named_gap(gap);
        let row = direction == Direction::Row && room != Room::Narrow;
        let share = if row && !blocks.is_empty() { (width - gap * (blocks.len() as f32 - 1.)) / blocks.len() as f32 } else { width };
        let children = blocks.iter().map(|block| {
            let drawn = self.block(block, shape, room, share, cx);
            if row {
                div().flex_1().min_w_0().child(drawn).into_any_element()
            } else {
                drawn
            }
        });
        let base = div().flex().gap(gap);
        let base = if row { base.flex_row() } else { base.flex_col() };
        let base = match align {
            Some(Align::Start) => base.items_start(),
            Some(Align::Center) => base.items_center(),
            Some(Align::End) => base.items_end(),
            Some(Align::Stretch) | None => base.items_stretch(),
        };
        base.children(children).into_any_element()
    }

    /// A markdown block: the blocks its Markdown reads as, spaced as typed blocks are where it stands, a section's heading
    /// with a section's room above it.
    fn markdown(&self, id: &str, shape: &Rc<Shape>, room: Room, width: Pixels, cx: &Context<Self>) -> AnyElement {
        let look = &shape.look;
        let drafted = matches!(self.place, super::Place::Draft | super::Place::Preview | super::Place::Doc);
        let read = self.marked.get(id).map(Vec::as_slice).unwrap_or_default();
        let blocks = read.iter().enumerate().map(|(at, block)| {
            let above = match &block.body {
                _ if at == 0 => px(0.),
                _ if drafted => look.length(token::SPACE_3),
                BlockBody::Heading { level: 2, .. } => shape.section(),
                _ => shape.gap(),
            };
            div().w_full().mt(above).child(self.block(block, shape, room, width, cx)).into_any_element()
        });
        let mut blocks: Vec<AnyElement> = blocks.collect();
        // A paragraph he opened with ↩ stands where he made it, in prose's type, until he types in it.
        if let Some((after, ghost)) = self.live_ghost(look, cx).filter(|_| self.live.as_ref().is_some_and(|live| live.block == id)) {
            let at = after.min(blocks.len());
            let above = if at == 0 { px(0.) } else { shape.gap() };
            // A blank doc's one paragraph says what goes there, until he types.
            let blank = self.place == super::Place::Doc && self.live.as_ref().is_some_and(|live| live.editor.read(cx).source().trim().is_empty());
            let words = div().relative().w_full().mt(above).text_size(look.length(token::TEXT_BASE)).line_height(gpui::relative(1.6)).text_color(look.color(token::FG_MUTED)).child(ghost);
            let words = words.when(blank, |words| words.child(div().absolute().top_0().left_0().child("Title")));
            blocks.insert(at, labelled(words.id("blocks-ghost"), Role::Group, if blank { "Title" } else { "New paragraph" }).into_any_element());
        }
        self.live_wrap(id, div().w_full().flex().flex_col().children(blocks).into_any_element(), cx)
    }

    /// The column's width as it was last laid out, or nothing before it was.
    #[allow(dead_code)]
    pub(super) fn column_width(&self) -> Pixels {
        self.bounds.get(COLUMN).map(|cell| cell.get().size.width).unwrap_or_default()
    }
}

/// A block's place in the column: what a walk and VoiceOver read a paragraph by.
pub(super) fn said_of(words: &str) -> String {
    let flat: String = words.split_whitespace().collect::<Vec<_>>().join(" ");
    let cut: String = flat.chars().take(60).collect();
    if cut.len() < flat.len() {
        format!("{}\u{2026}", cut.trim_end())
    } else {
        cut
    }
}

/// A group named as a person reads it.
pub(super) fn group(id: String, name: impl Into<SharedString>, child: impl IntoElement) -> AnyElement {
    labelled(div().id(SharedString::from(id)).w_full().child(child), Role::Group, name).into_any_element()
}
