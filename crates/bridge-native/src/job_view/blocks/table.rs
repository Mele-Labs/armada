//! A table: rows on the page with hairlines between them, small muted labels over the columns, and no column lines,
//! stripes or box. A status is a dot and a word that never wraps; a number stands at the right.

use std::rc::Rc;

use gpui::{div, point, prelude::*, px, AnyElement, FontWeight, Pixels, Role, SharedString};
use ipc::blocks::{Cell, CellKind, Column};

use super::find::piece;
use super::theme::{hue, Shape};
use super::BlockPage;
use crate::job_view::rows::tip;
use crate::labels::labelled;
use crate::look::{token, Look};

/// How wide a column stands: room for its longest words where they are short, a status or a number always so. None for
/// a column of longer words, which shares what is left and wraps.
fn width_of(column: &Column, rows: &[Vec<Cell>], at: usize, look: &Look) -> Option<Pixels> {
    let longest = rows.iter().filter_map(|row| row.get(at)).map(|cell| cell.text().chars().count()).chain(std::iter::once(column.label().chars().count())).max().unwrap_or(0);
    // A character of the table's type is about half its size wide, and a status adds its dot.
    let per = look.length(token::TEXT_SM) * 0.58;
    let dot = if column.kind() == CellKind::Status { look.length(token::SPACE_4) } else { px(0.) };
    // Each cell keeps room either side of its words.
    let wide = per * longest as f32 + dot + look.length(token::SPACE_3) * 2.;
    let most = look.length(token::SPACE_12) * 4.;
    match column.kind() {
        CellKind::Status | CellKind::Number => Some(wide.min(most)),
        _ => (wide <= most).then_some(wide),
    }
}

impl BlockPage {
    pub(super) fn table(&self, id: &str, columns: &[Column], rows: &[Vec<Cell>], shape: &Rc<Shape>) -> AnyElement {
        let look = &shape.look;
        let mut widths: Vec<Option<Pixels>> = columns.iter().enumerate().map(|(at, column)| width_of(column, rows, at, look)).collect();
        // Where every column is short, the widest takes what is left.
        if widths.iter().all(Option::is_some) {
            if let Some((widest, _)) = widths.iter().enumerate().filter(|(at, _)| columns.get(*at).is_some_and(|column| column.kind() == CellKind::Text)).max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal)) {
                widths[widest] = None;
            }
        }
        let flexible: Vec<bool> = widths.iter().map(Option::is_none).collect();
        let place = |at: usize, cell: gpui::Stateful<gpui::Div>| -> gpui::Stateful<gpui::Div> {
            let right = columns.get(at).is_some_and(|column| column.kind() == CellKind::Number);
            let cell = match widths.get(at).copied().flatten() {
                Some(wide) => cell.flex_none().w(wide),
                None => cell.flex_1().min_w_0(),
            };
            if right {
                cell.flex().justify_end()
            } else {
                cell.flex()
            }
        };
        let head = div()
            .flex()
            .items_center()
            .pb(look.length(token::SPACE_2))
            .border_b(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(token::FG_SUBTLE))
            .children(columns.iter().enumerate().map(|(at, column)| {
                let label = column.label().to_string();
                labelled(place(at, div().id(SharedString::from(format!("blocks-column:{id}:{at}")))).px(look.length(token::SPACE_3)).child(self.marked_within(&piece(id, &format!("l{at}")), &label, look, point(look.length(token::SPACE_3), look.length(token::SPACE_2)))), Role::ColumnHeader, label)
            }));
        let last = rows.len().saturating_sub(1);
        // A cell's words reach its padding, so a drag from anywhere in a cell starts on its words. The padding is on the
        // box that clips them, as a press is only heard inside it.
        let reach = point(look.length(token::SPACE_3), look.length(token::SPACE_3));
        let lines = rows.iter().enumerate().map(|(row, cells)| {
            let name = cells.first().map(|cell| cell.text().to_string()).unwrap_or_default();
            labelled(
                div()
                    .id(SharedString::from(format!("blocks-row:{id}:{row}")))
                    .flex()
                    .items_start()
                    .when(row != last, |line| line.border_b(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_SUBTLE)))
                    .hover(|style| style.bg(look.color(token::FG_DEFAULT).opacity(0.03)))
                    .text_size(look.length(token::TEXT_SM))
                    .line_height(look.length(token::LEADING_SM))
                    .text_color(look.color(token::FG_MUTED))
                    .children((0..columns.len()).map(|at| {
                        let cell = cells.get(at);
                        let kind = columns.get(at).map_or(CellKind::Text, Column::kind);
                        let text = cell.map(|cell| cell.text().to_string()).unwrap_or_default();
                        let drawn = match (kind, cell.and_then(Cell::tone)) {
                            (CellKind::Status, tone) => {
                                let ink = look.color(tone.map_or(token::FG_MUTED, hue));
                                div()
                                    .flex_1()
                                    .flex()
                                    .items_center()
                                    .gap(look.length(token::SPACE_2))
                                    .p(look.length(token::SPACE_3))
                                    .whitespace_nowrap()
                                    .text_color(ink)
                                    .child(div().flex_none().size(look.length(token::SPACE_2) - look.length(token::BORDER_WIDTH)).rounded_full().bg(ink))
                                    .child(self.marked_within(&piece(id, &format!("c{row}.{at}")), &text, look, reach))
                                    .into_any_element()
                            }
                            (_, tone) => div()
                                .min_w_0()
                                .when(kind != CellKind::Number, |words| words.flex_1())
                                .p(look.length(token::SPACE_3))
                                .when(!flexible.get(at).copied().unwrap_or(false), |words| words.truncate())
                                .when_some(tone, |words, tone| words.text_color(look.color(hue(tone))))
                                .child(self.marked_within(&piece(id, &format!("c{row}.{at}")), &text, look, reach))
                                .into_any_element(),
                        };
                        let cell_id = SharedString::from(format!("blocks-cell:{id}:{row}:{at}"));
                        labelled(place(at, div().id(cell_id)).tooltip(tip(SharedString::from(text.clone()))).child(drawn), Role::Cell, text)
                    })),
                Role::Row,
                name,
            )
        });
        labelled(div().id(SharedString::from(format!("blocks-table:{id}"))).w_full().flex().flex_col().child(head).children(lines), Role::Table, "Table").into_any_element()
    }
}
