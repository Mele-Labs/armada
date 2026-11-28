//! An item's form: the one part of an artifact that a To review item or an Operator's card draws as its body, for any host.
//! A picture, takes to pick from, a table, a page to open, or buttons, with the Operator's read under it. **The host keeps
//! what a press does**: the form only says which take, button or page it was, through one callback.
//!
//! The takes are tiles in the Job's own look (`take_tile`, which the Job's takes part draws too). 1 to n pick a take, the
//! arrows move between the tiles, and Return or Space on a tile picks it. The first take is the pick, marked My pick, unless
//! a take's title marks it the Job's.

use std::rc::Rc;

use gpui::{div, prelude::*, px, AnyElement, App, Div, FocusHandle, FontWeight, Hsla, KeyDownEvent, Role, SharedString, Stateful, Window};
use ipc::{ItemForm, PageAct, PartAction, PartContent, PartTake};

use crate::labels::labelled;
use crate::look::{token, Look};
use crate::scene::{Clock, Fit, Lens};
use crate::titlebar::parts::{glyph, kbd, tip};

/// What a press on a form asks of its host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FormAct {
    /// A take, by its id.
    Pick { take: String },
    /// A button, by its action's id.
    Press { action: String },
    /// The page, by its path.
    OpenPage { path: String },
}

/// What the host does with a press.
pub type OnForm = Rc<dyn Fn(FormAct, &mut Window, &mut App)>;

/// A take's title and whether the Job marked it as its pick, in the words it wrote: `B Rail (Job's pick)`.
pub(crate) fn pick_mark(title: &str) -> (&str, bool) {
    match title.trim_end().strip_suffix("(Job's pick)") {
        Some(rest) => (rest.trim_end(), true),
        None => (title, false),
    }
}

/// The take a form marks as the pick, and the mark's words: the one the Job marked, else the first, the Operator's.
fn pick_of(takes: &[PartTake]) -> Option<(usize, &'static str)> {
    match takes.iter().position(|take| pick_mark(&take.title).1) {
        Some(at) => Some((at, "Job's pick")),
        None => (!takes.is_empty()).then_some((0, "My pick")),
    }
}

/// The take a digit picks: 1 is the first. None where the key is no digit or there is no such take.
pub(crate) fn take_of_digit(key: &str, takes: usize) -> Option<usize> {
    let number = key.parse::<usize>().ok()?;
    (1..=takes.min(9)).contains(&number).then(|| number - 1)
}

/// **The form whole**: its part, then `read` under it. `id` names its elements apart from any other form drawn beside it.
/// `focus` holds a kept handle for each take, in order, so the arrows can move between them; a take without one takes the
/// keys as it is drawn and the arrows pass it by.
pub fn item_form(id: &str, form: &ItemForm, read: Option<&str>, focus: &[FocusHandle], look: &Look, on: OnForm) -> AnyElement {
    let key = format!("{id}:{}:{}", form.artifact, form.part.id);
    let body = match &form.part.content {
        PartContent::Drawing { scene } => picture(&key, &form.part.drawn, scene, look),
        PartContent::Takes { takes, .. } => takes_row(&key, takes, focus, look, on),
        PartContent::Table { columns, rows } => Some(table(&key, columns, rows, look)),
        PartContent::Page { path } => Some(page_row(&key, path, look, on)),
        PartContent::Buttons { actions } => Some(buttons(&key, actions, look, on)),
        // Words and a prototype are no item's form: Fleet names a picture, takes, a table, a page or buttons.
        PartContent::Words { .. } | PartContent::Prototype(_) => None,
    };
    let read = read.filter(|read| !read.trim().is_empty()).map(|read| {
        labelled(
            div()
                .id(SharedString::from(format!("form-read:{key}")))
                .text_size(look.length(token::TEXT_SM))
                .line_height(look.length(token::LEADING_SM))
                .text_color(look.color(token::FG_MUTED))
                .child(SharedString::from(read.to_string())),
            Role::Paragraph,
            read.to_string(),
        )
    });
    div().flex().flex_col().gap(look.length(token::SPACE_3)).children(body).children(read).into_any_element()
}

/// A scene's JSON drawn to fill its width: it stands as tall as its canvas's own shape asks, up to `tall`, and is centred
/// where that leaves room at the sides. `flat` draws it with square corners.
pub(crate) fn scene_column(key: &str, text: &str, tall: gpui::Pixels, look: &Look, flat: bool) -> Option<AnyElement> {
    let raw: ipc::RawScene = ipc::decode("a part's scene", text.as_bytes()).ok()?;
    let scene = crate::scene::read(key, &raw)?;
    // The canvas's shape is known once it has been drawn; the frame before that draws at a plain 16 to 10 and draws again.
    let canvas = crate::scene::canvas_size(key);
    let ratio = canvas.map_or(1.6, |(w, h)| (w / h).clamp(0.2, 8.));
    // No wider than the drawing stands at its most (its own size, or twice it), so a chip-sized mock is not given the column.
    let widest = canvas.map_or(f32::INFINITY, |(w, _)| w * Fit::Column.most_zoom(&scene));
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
                    .child(crate::scene::view(SharedString::from(key.to_string()), scene, Fit::Column, Clock::default(), Lens::default())),
            )
            .into_any_element(),
    )
}

/// The picture in a well, a hairline round it.
fn picture(key: &str, drawn: &str, scene: &str, look: &Look) -> Option<AnyElement> {
    let drawn = scene_column(&format!("form-picture:{key}:{drawn}"), scene, look.length(token::SPACE_12) * 5., look, false)?;
    Some(
        labelled(
            div()
                .id(SharedString::from(format!("form-picture:{key}")))
                .w_full()
                .p(look.length(token::SPACE_2))
                .rounded(look.length(token::RADIUS_LG))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_SUBTLE))
                .bg(look.color(token::SURFACE_WELL))
                .child(drawn),
            Role::Image,
            "Picture",
        )
        .into_any_element(),
    )
}

/// One take's tile, as the Job's takes and an item's form both draw it. The press is the caller's to add.
pub(crate) struct Tile<'a> {
    /// What names the tile's elements, with `at`.
    pub key: &'a str,
    pub at: usize,
    pub title: &'a str,
    /// The words in the tooltip on the title: the take's whole title.
    pub whole: &'a str,
    /// Drawn after the title, such as the pick's mark, in its ink.
    pub mark: Option<(&'static str, Hsla)>,
    /// At the head's start: a radio, or the key that picks it.
    pub lead: AnyElement,
    /// At the head's end, such as the way to see it larger.
    pub tail: Option<AnyElement>,
    /// The picture under the head.
    pub thumb: Option<AnyElement>,
    /// Chosen: its frame in the accent, lifted.
    pub on: bool,
    /// It can be picked: it takes a press and the keys.
    pub open: bool,
    /// Its kept handle, where its host keeps one.
    pub focus: Option<&'a FocusHandle>,
}

/// The tile: its head of lead, title, mark and tail, then its picture, in a raised frame.
pub(crate) fn take_tile(tile: Tile, look: &Look) -> Stateful<Div> {
    let Tile { key, at, title, whole, mark, lead, tail, thumb, on, open, focus } = tile;
    let head = div()
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_2))
        .px(look.length(token::SPACE_3))
        .py(look.length(token::SPACE_2))
        .child(lead)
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
        .bg(look.color(token::BG_RAISED))
        .border(look.length(token::BORDER_WIDTH) * 2.)
        .border_color(if on { accent } else { look.color(token::BORDER_SUBTLE) })
        .when(on, |tile| tile.shadow(look.shadows(token::SHADOW_CARD)))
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

/// The takes as tiles: up to three a row, four standing two and two. A press, Return or Space on a tile, or its digit, picks it.
fn takes_row(key: &str, takes: &[PartTake], focus: &[FocusHandle], look: &Look, on: OnForm) -> Option<AnyElement> {
    if takes.is_empty() {
        return None;
    }
    let pick = pick_of(takes);
    let across = if takes.len() == 4 { 2 } else { takes.len().min(3) };
    let handles: Rc<Vec<FocusHandle>> = Rc::new(focus.to_vec());
    let tiles: Vec<AnyElement> = takes
        .iter()
        .enumerate()
        .map(|(at, take)| {
            let (title, _) = pick_mark(&take.title);
            let mark = pick.filter(|(pick, _)| *pick == at).map(|(_, said)| (said, look.color(token::OPERATOR)));
            let thumb = take.scene.as_deref().and_then(|scene| scene_column(&format!("form-take:{key}:{at}:{}", scene.len()), scene, look.length(token::SPACE_12) * 3., look, false)).map(|picture| div().px(look.length(token::SPACE_3)).pb(look.length(token::SPACE_3)).child(picture).into_any_element());
            let tile = take_tile(Tile { key, at, title, whole: title, mark, lead: kbd((at + 1).to_string(), look).into_any_element(), tail: None, thumb, on: false, open: true, focus: handles.get(at) }, look);
            let (press, id) = (on.clone(), take.id.clone());
            let (moves, count) = (handles.clone(), takes.len());
            let tile = tile
                .on_click(move |_, window, cx| press(FormAct::Pick { take: id.clone() }, window, cx))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    let by = match event.keystroke.key.as_str() {
                        "left" | "up" => count - 1,
                        "right" | "down" => 1,
                        _ => return,
                    };
                    if let Some(to) = moves.get((at + by) % count) {
                        cx.stop_propagation();
                        crate::ui_sounds::moved();
                        window.focus(to, cx);
                    }
                });
            let name = match mark {
                Some((said, _)) => format!("Pick {title}, {said}"),
                None => format!("Pick {title}"),
            };
            labelled(tile, Role::Button, name).into_any_element()
        })
        .collect();
    let mut tiles = tiles.into_iter();
    let rows: Vec<AnyElement> = (0..takes.len().div_ceil(across))
        .map(|_| {
            let row: Vec<AnyElement> = tiles.by_ref().take(across).collect();
            let fill = (row.len()..across).map(|_| div().flex_1().min_w_0().into_any_element());
            div().flex().gap(look.length(token::SPACE_3)).children(row).children(fill).into_any_element()
        })
        .collect();
    let ids: Vec<String> = takes.iter().map(|take| take.id.clone()).collect();
    Some(
        labelled(
            div()
                .id(SharedString::from(format!("form-takes:{key}")))
                .flex()
                .flex_col()
                .gap(look.length(token::SPACE_3))
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if event.keystroke.modifiers.modified() {
                        return;
                    }
                    if let Some(at) = take_of_digit(&event.keystroke.key, ids.len()) {
                        cx.stop_propagation();
                        on(FormAct::Pick { take: ids[at].clone() }, window, cx);
                    }
                })
                .children(rows),
            Role::Group,
            "Takes",
        )
        .into_any_element(),
    )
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

/// The page: a row naming it, which opens it.
fn page_row(key: &str, path: &str, look: &Look, on: OnForm) -> AnyElement {
    let accent = look.color(token::ACCENT);
    let page = path.to_string();
    labelled(
        div()
            .id(SharedString::from(format!("form-page:{key}")))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(look.length(token::H_CONTROL_LG))
            .px(look.length(token::SPACE_3))
            .rounded(look.length(token::RADIUS_LG))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(token::BORDER_DEFAULT))
            .bg(look.color(token::BG_OVERLAY))
            .text_size(look.length(token::TEXT_SM))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tab_index(0)
            .focus_visible(move |style| style.border_color(accent))
            .tooltip(tip("Open the page"))
            .child(glyph("scroll-text", look.length(token::SPACE_4), look.color(token::FG_MUTED)))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(path.to_string())))
            .child(div().flex_none().text_size(look.length(token::TEXT_XS)).text_color(look.color(token::FG_MUTED)).child("Open"))
            .child(glyph("chevron-right", look.length(token::SPACE_4), look.color(token::FG_MUTED)))
            .on_click(move |_, window, cx| on(FormAct::OpenPage { path: page.clone() }, window, cx)),
        Role::Button,
        format!("Open page {path}"),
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

/// The buttons, each its label, what it does in its tooltip.
fn buttons(key: &str, actions: &[PartAction], look: &Look, on: OnForm) -> AnyElement {
    let accent = look.color(token::ACCENT);
    let presses = actions.iter().map(|action| {
        let (press, id) = (on.clone(), action.id.clone());
        labelled(
            div()
                .id(SharedString::from(format!("form-press:{key}:{}", action.id)))
                .flex_none()
                .flex()
                .items_center()
                .h(look.length(token::H_CONTROL))
                .px(look.length(token::SPACE_3))
                .rounded(look.length(token::RADIUS_MD))
                .border(look.length(token::BORDER_WIDTH))
                .border_color(look.color(token::BORDER_STRONG))
                .bg(look.color(token::BG_OVERLAY))
                .text_size(look.length(token::TEXT_XS))
                .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                .text_color(look.color(token::FG_DEFAULT))
                .cursor_pointer()
                .hover(|style| style.bg(look.color(token::BG_HOVER)))
                .tab_index(0)
                .focus_visible(move |style| style.border_color(accent))
                .tooltip(tip(act_tip(action.act)))
                .child(SharedString::from(action.label.clone()))
                .on_click(move |_, window, cx| press(FormAct::Press { action: id.clone() }, window, cx)),
            Role::Button,
            action.label.clone(),
        )
    });
    labelled(div().id(SharedString::from(format!("form-buttons:{key}"))).flex().flex_wrap().gap(look.length(token::SPACE_2)).children(presses), Role::Group, "Buttons").into_any_element()
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{Context, TestAppContext, VisualTestContext};
    use ipc::{ArtifactPart, PartState, VoteForm};

    use super::*;
    use crate::look::ActiveLook;

    /// A host that draws one form and keeps what each press asked.
    struct Host {
        form: ItemForm,
        read: Option<String>,
        focus: Vec<FocusHandle>,
        acts: Rc<RefCell<Vec<FormAct>>>,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let look = cx.look().clone();
            let acts = self.acts.clone();
            // The window's root clears its labels each frame, as the app's does.
            crate::labels::label_root(div().size_full().child(item_form("item", &self.form, self.read.as_deref(), &self.focus, &look, Rc::new(move |act, _, _| acts.borrow_mut().push(act)))))
        }
    }

    fn form(content: PartContent) -> ItemForm {
        let part = ArtifactPart { id: "part".into(), content, asks: true, state: PartState::Open, revision: 1, drawn: "part-1".into(), added: ipc::Instant::carried("2026-11-28T10:00:00Z"), answer: None, question: None };
        ItemForm { artifact: "Pocket".into(), part }
    }

    const BOXES: &str = r#"{"nodes":[{"id":"a","kind":"box","x":0,"y":0,"w":120,"h":40,"title":"Header","color":"amber"}],"edges":[]}"#;

    fn takes() -> PartContent {
        let take = |id: &str, title: &str| PartTake { id: id.into(), title: title.into(), scene: Some(BOXES.into()) };
        PartContent::Takes { question: None, form: VoteForm::Pick, takes: vec![take("header", "Header"), take("tabs", "Tab bar"), take("both", "Both")], parts: Vec::new() }
    }

    fn open<'a>(cx: &'a mut TestAppContext, content: PartContent, read: Option<&str>) -> (Rc<RefCell<Vec<FormAct>>>, Vec<FocusHandle>, &'a mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
        });
        let acts: Rc<RefCell<Vec<FormAct>>> = Rc::default();
        let held = acts.clone();
        let (host, cx) = cx.add_window_view(|_, cx| Host { form: form(content), read: read.map(str::to_string), focus: (0..3).map(|_| cx.focus_handle()).collect(), acts: held });
        let focus = host.read_with(cx, |host, _| host.focus.clone());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (acts, focus, cx)
    }

    fn names(cx: &mut VisualTestContext, role: Role) -> Vec<String> {
        cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().drawn(window.window_handle().window_id()).iter().filter(|one| one.role == role).map(|one| one.name.to_string()).collect())
    }

    fn press_on(cx: &mut VisualTestContext, role: Role, name: &str) {
        let at = cx.update(|window, cx| cx.default_global::<crate::labels::LabelBook>().find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds)).unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_click(at.center(), gpui::Modifiers::none());
        cx.run_until_parked();
    }

    /// A key down and, for Return and Space, up again, as a finger sends it: the release presses a focused element.
    fn strike(cx: &mut VisualTestContext, key: &'static str) {
        cx.simulate_keystrokes(key);
        if matches!(key, "enter" | "space") {
            cx.update(|window, cx| {
                use gpui::InputEvent as _;
                window.dispatch_event(gpui::KeyUpEvent { keystroke: gpui::Keystroke::parse(key).expect("a key") }.to_platform_input(), cx);
            });
        }
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn a_picture_form_draws_the_scene_with_the_read_under_it(cx: &mut TestAppContext) {
        let (acts, _, cx) = open(cx, PartContent::Drawing { scene: BOXES.into() }, Some("The header holds it."));
        assert_eq!(names(cx, Role::Image), ["Picture"]);
        assert_eq!(names(cx, Role::Paragraph), ["The header holds it."]);
        assert!(acts.borrow().is_empty());
    }

    #[gpui::test]
    fn a_takes_form_draws_a_tile_each_with_my_pick_on_the_first_and_a_press_picks_it(cx: &mut TestAppContext) {
        let (acts, _, cx) = open(cx, takes(), None);
        assert_eq!(names(cx, Role::Button), ["Pick Header, My pick", "Pick Tab bar", "Pick Both"]);
        press_on(cx, Role::Button, "Pick Tab bar");
        assert_eq!(*acts.borrow(), [FormAct::Pick { take: "tabs".into() }]);
    }

    #[gpui::test]
    fn keys_one_to_n_pick_the_take_in_that_place_and_the_arrows_and_return_pick_the_one_with_the_keys(cx: &mut TestAppContext) {
        let (acts, focus, cx) = open(cx, takes(), None);
        cx.update(|window, cx| window.focus(&focus[0], cx));
        strike(cx, "3");
        strike(cx, "4");
        assert_eq!(*acts.borrow(), [FormAct::Pick { take: "both".into() }], "4 is past the last take");
        strike(cx, "right");
        strike(cx, "enter");
        strike(cx, "left");
        strike(cx, "left");
        strike(cx, "space");
        assert_eq!(acts.borrow()[1..], [FormAct::Pick { take: "tabs".into() }, FormAct::Pick { take: "both".into() }], "← from the first wraps to the last");
    }

    #[gpui::test]
    fn a_table_form_draws_its_columns_in_a_header_and_a_row_each(cx: &mut TestAppContext) {
        let columns = vec!["Slot".to_string(), "Behind main".to_string()];
        let rows = vec![vec!["slot-3".to_string(), "14 commits".to_string()], vec!["slot-7".to_string()]];
        let (_, _, cx) = open(cx, PartContent::Table { columns, rows }, None);
        assert_eq!(names(cx, Role::Table), ["Table"]);
        assert_eq!(names(cx, Role::ColumnHeader), ["Slot", "Behind main"]);
        assert_eq!(names(cx, Role::Row), ["Columns", "slot-3", "slot-7"]);
        assert_eq!(names(cx, Role::Cell), ["slot-3", "14 commits", "slot-7", ""], "a short row keeps its cells in their columns");
    }

    #[gpui::test]
    fn a_page_form_is_a_row_naming_the_page_and_a_press_opens_it(cx: &mut TestAppContext) {
        let (acts, _, cx) = open(cx, PartContent::Page { path: "pocket-review.html".into() }, None);
        press_on(cx, Role::Button, "Open page pocket-review.html");
        assert_eq!(*acts.borrow(), [FormAct::OpenPage { path: "pocket-review.html".into() }]);
    }

    #[gpui::test]
    fn a_buttons_form_draws_each_label_and_a_press_names_its_action(cx: &mut TestAppContext) {
        let action = |id: &str, label: &str| PartAction { id: id.into(), act: PageAct::Message, label: label.into(), item: None, brief: None, repository: None, ask: None, option: None };
        let (acts, _, cx) = open(cx, PartContent::Buttons { actions: vec![action("rebase", "Rebase"), action("leave", "Leave")] }, None);
        assert!(["Rebase", "Leave"].iter().all(|label| names(cx, Role::Button).iter().any(|one| one == label)));
        press_on(cx, Role::Button, "Leave");
        assert_eq!(*acts.borrow(), [FormAct::Press { action: "leave".into() }]);
    }
}
