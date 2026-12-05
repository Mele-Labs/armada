//! The parts of an item's form that a Job's parts card draws: a take's tile, a table, a scene filling its column, and
//! what a button of a buttons part does.

use gpui::{div, prelude::*, px, AnyElement, Div, FocusHandle, FontWeight, Hsla, Role, SharedString, Stateful};
use ipc::PageAct;

use crate::labels::labelled;
use crate::look::{token, Look};
use crate::scene::{Clock, Fit, Lens};
use crate::titlebar::parts::tip;

/// A take's title and whether the Job marked it as its pick, in the words it wrote: `B Rail (Job's pick)`.
pub(crate) fn pick_mark(title: &str) -> (&str, bool) {
    match title.trim_end().strip_suffix("(Job's pick)") {
        Some(rest) => (rest.trim_end(), true),
        None => (title, false),
    }
}

/// The take a digit picks: 1 is the first. None where the key is no digit or there is no such take.
pub(crate) fn take_of_digit(key: &str, takes: usize) -> Option<usize> {
    let number = key.parse::<usize>().ok()?;
    (1..=takes.min(9)).contains(&number).then(|| number - 1)
}

/// A scene's JSON drawn to fill its width: it stands as tall as its canvas's own shape asks, up to `tall`, and is centred
/// where that leaves room at the sides. `flat` draws it with square corners.
pub(crate) fn scene_column(key: &str, text: &str, tall: gpui::Pixels, look: &Look, flat: bool) -> Option<AnyElement> {
    scene_fitted(key, text, tall, look, flat, Fit::Column, None)
}

/// As `scene_column`, with a mock drawn up to twice its own size so it fills its width: a take in the Needs you card.
pub(crate) fn scene_filling(key: &str, text: &str, tall: gpui::Pixels, look: &Look) -> Option<AnyElement> {
    scene_fitted(key, text, tall, look, false, Fit::Fill, None)
}

/// A take of a score vote, filling (`fill`) or in its column, with his marks on its named parts.
pub(crate) fn scene_scored(key: &str, text: &str, tall: gpui::Pixels, look: &Look, flat: bool, fill: bool, score: std::rc::Rc<crate::scene::Score>) -> Option<AnyElement> {
    scene_fitted(key, text, tall, look, flat, if fill { Fit::Fill } else { Fit::Column }, Some(score))
}

fn scene_fitted(key: &str, text: &str, tall: gpui::Pixels, look: &Look, flat: bool, fit: Fit, score: Option<std::rc::Rc<crate::scene::Score>>) -> Option<AnyElement> {
    let raw: ipc::RawScene = ipc::decode("a part's scene", text.as_bytes()).ok()?;
    let scene = crate::scene::read(key, &raw)?;
    // The canvas's shape is known once it has been drawn; the frame before that draws at a plain 16 to 10 and draws again.
    let canvas = crate::scene::canvas_size(key);
    let ratio = canvas.map_or(1.6, |(w, h)| (w / h).clamp(0.2, 8.));
    // No wider than the drawing stands at its most (its own size, or twice it), so a chip-sized mock is not given the column.
    let widest = canvas.map_or(f32::INFINITY, |(w, _)| w * fit.most_zoom(&scene));
    Some(
        div()
            .w_full()
            .flex()
            .justify_center()
            .child(
                div()
                    .relative()
                    .w_full()
                    .max_w((tall * ratio).min(px(widest)))
                    .aspect_ratio(ratio)
                    .overflow_hidden()
                    .when(!flat, |picture| picture.rounded(look.length(token::RADIUS_MD)))
                    .child(match score {
                        Some(score) => crate::scene::view_scored(SharedString::from(key.to_string()), scene, fit, Lens::default(), score).into_any_element(),
                        None => crate::scene::view(SharedString::from(key.to_string()), scene, fit, Clock::default(), Lens::default()).into_any_element(),
                    }),
            )
            .into_any_element(),
    )
}

/// One take's tile, as the Job's takes draw it. The press is the caller's to add.
pub(crate) struct Tile<'a> {
    /// What names the tile's elements, with `at`.
    pub key: &'a str,
    pub at: usize,
    pub title: &'a str,
    /// The words in the tooltip on the title: the take's whole title.
    pub whole: &'a str,
    /// Drawn after the title, such as the pick's mark, in its ink.
    pub mark: Option<(&'static str, Hsla)>,
    /// At the head's start: a radio, or the key that picks it. None where no take is picked.
    pub lead: Option<AnyElement>,
    /// At the head's end, such as the way to see it larger.
    pub tail: Option<AnyElement>,
    /// The picture under the head.
    pub thumb: Option<AnyElement>,
    /// Chosen: an accent hairline round it, and the accent's tint inside.
    pub on: bool,
    /// In front of the keys: a focus ring round it, twice a hairline.
    pub front: bool,
    /// It can be picked: it takes a press and the keys.
    pub open: bool,
    /// Its kept handle, where its host keeps one.
    pub focus: Option<&'a FocusHandle>,
}

/// The tile: its head of lead, title, mark and tail, then its picture, in a raised frame.
pub(crate) fn take_tile(tile: Tile, look: &Look) -> Stateful<Div> {
    let Tile { key, at, title, whole, mark, lead, tail, thumb, on, front, open, focus } = tile;
    let head = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .children(lead)
        .child(
            div()
                .id(SharedString::from(format!("take-title:{key}:{at}")))
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(look.length(token::SPACE_1))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .tooltip(tip(SharedString::from(whole.to_string())))
                .child(div().min_w_0().truncate().child(SharedString::from(title.to_string())))
                .children(mark.map(|(said, ink)| div().flex_none().text_color(ink).child(said))),
        )
        .children(tail);
    let accent = look.color(token::ACCENT);
    let tile = div()
        .id(SharedString::from(format!("take:{key}:{at}")))
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .overflow_hidden()
        .rounded(look.length(token::RADIUS_LG))
        .bg(if on { accent.opacity(0.1) } else { look.color(token::BG_RAISED) })
        .border(look.length(token::BORDER_WIDTH) * if front { 2. } else { 1. })
        .border_color(if on { accent } else if front { look.color(token::EDGE_FOCUS) } else { look.color(token::BORDER_SUBTLE) })
        .child(head)
        .children(thumb);
    if !open {
        return tile;
    }
    let tile = tile.cursor_pointer().hover(|style| style.border_color(if on { accent } else { look.color(token::BORDER_STRONG) }));
    let tile = match focus {
        Some(handle) => tile.track_focus(handle).tab_stop(true),
        None => tile.tab_index(0),
    };
    tile.focus_visible(move |style| style.border_color(accent))
}

/// A table: its columns in a header band with weight, then each row on a hairline, every cell in its column's place.
pub(crate) fn table(key: &str, columns: &[String], rows: &[Vec<String>], look: &Look) -> AnyElement {
    let cell = |id: String, text: &str, role: Role| {
        labelled(
            div()
                .id(SharedString::from(id))
                .flex_1()
                .min_w_0()
                .px(look.length(token::SPACE_3))
                .py(look.length(token::SPACE_2))
                .truncate()
                .tooltip(tip(SharedString::from(text.to_string())))
                .child(SharedString::from(text.to_string())),
            role,
            text.to_string(),
        )
    };
    let head = labelled(
        div()
            .id(SharedString::from(format!("table-head:{key}")))
            .flex()
            .bg(look.color(token::BG_OVERLAY))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(look.color(token::FG_MUTED))
            .children(columns.iter().enumerate().map(|(at, column)| cell(format!("table-column:{key}:{at}"), column, Role::ColumnHeader))),
        Role::Row,
        "Columns",
    );
    let lines = rows.iter().enumerate().map(|(row, cells)| {
        let name = cells.first().cloned().unwrap_or_default();
        labelled(
            div()
                .id(SharedString::from(format!("table-row:{key}:{row}")))
                .flex()
                .border_t(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .text_size(look.length(token::TEXT_XS))
                .line_height(look.length(token::LEADING_XS))
                .text_color(look.color(token::FG_DEFAULT))
                .children((0..columns.len().max(cells.len())).map(|at| cell(format!("table-cell:{key}:{row}:{at}"), cells.get(at).map_or("", String::as_str), Role::Cell))),
            Role::Row,
            name,
        )
    });
    labelled(
        div()
            .id(SharedString::from(format!("table:{key}")))
            .w_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_RAISED))
            .child(head)
            .children(lines),
        Role::Table,
        "Table",
    )
    .into_any_element()
}

/// What a button of a buttons part does, in its tooltip.
pub(crate) fn act_tip(act: PageAct) -> &'static str {
    match act {
        PageAct::Message => "Sends it to the Job",
        PageAct::Start => "Starts a Job",
        PageAct::Answer => "Answers the Job's ask",
        PageAct::Close => "Closes the issues it lists in its tracker",
    }
}

#[cfg(test)]
mod tests {
    use gpui::{Context, TestAppContext, VisualTestContext, Window};

    use super::*;
    use crate::look::ActiveLook;

    /// A host that draws one table.
    struct Host {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let look = cx.look().clone();
            // The window's root clears its labels each frame, as the app's does.
            crate::labels::label_root(div().size_full().child(table("item", &self.columns, &self.rows, &look)))
        }
    }

    fn names(cx: &mut VisualTestContext, role: Role) -> Vec<String> {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role).map(|one| one.name.to_string()).collect())
    }

    #[gpui::test]
    fn a_table_draws_its_columns_in_a_header_and_a_row_each(cx: &mut TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let columns = vec!["Slot".to_string(), "Behind main".to_string()];
        let rows = vec![vec!["slot-3".to_string(), "14 commits".to_string()], vec!["slot-7".to_string()]];
        let (_, cx) = cx.add_window_view(|_, _| Host { columns, rows });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(names(cx, Role::Table), ["Table"]);
        assert_eq!(names(cx, Role::ColumnHeader), ["Slot", "Behind main"]);
        assert_eq!(names(cx, Role::Row), ["Columns", "slot-3", "slot-7"]);
        assert_eq!(names(cx, Role::Cell), ["slot-3", "14 commits", "slot-7", ""], "a short row keeps its cells in their columns");
    }
}
