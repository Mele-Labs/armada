//! Compare the Mac app's fixture renderer with the HTML fixture laid out by WebKit.

use base64::Engine as _;
use gpui::{div, img, prelude::*, px, Context, Entity, FocusHandle, Role, Subscription, Window};
use serde_json::Value;

use super::{step, Step, Verb};
use crate::labels::labelled;
use crate::web::{self, Appearance};

#[path = "../../../armada-mac/src/voyage_row_fixture.rs"]
mod fixture;

const HTML: &str = include_str!("../../../armada-mac/design/fixtures/voyage-row/edited.html");
const MONA: &[u8] = include_bytes!("../../../armada-mac/design/fixtures/voyage-row/mona-sans.woff2");
const COMMISSIONER: &[u8] = include_bytes!("../../../armada-mac/design/fixtures/voyage-row/commissioner.woff2");
const WIDTH: f32 = 360.;

pub(super) static STEPS: &[Step] = &[
    step("Compare the label, spacing, background and trailing action in both rows.", Verb::Look, "group", "HTML Voyage row"),
    step("Tab to Review Voyage and compare the focus outline.", Verb::Key("tab"), "status", "Review Voyage focused"),
    step("Press Enter to invoke the edited fixture operation.", Verb::Key("enter"), "status", "voyage.review"),
];

fn html(focused: bool) -> String {
    let fonts = base64::engine::general_purpose::STANDARD;
    let css = fixture::CSS
        .replace("mona-sans.woff2", &format!("data:font/woff2;base64,{}", fonts.encode(MONA)))
        .replace("commissioner.woff2", &format!("data:font/woff2;base64,{}", fonts.encode(COMMISSIONER)));
    let document = HTML.replace("<link rel=\"stylesheet\" href=\"row.css\">", &format!("<style>{css}</style>"));
    if focused {
        document.replace("<article ", "<article data-review-focus ")
    } else {
        document
    }
}

pub(super) struct Parity {
    row: Entity<fixture::VoyageRow>,
    pub(super) keys: FocusHandle,
    html: Option<Result<(web::Rendered, web::Rendered), String>>,
    _focus: [Subscription; 2],
}

impl Parity {
    pub(super) fn new(spec: Value, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let scale = window.scale_factor();
        let normal = web::render_html(html(false), WIDTH, scale, Appearance::Dark, cx);
        let focused = web::render_html(html(true), WIDTH, scale, Appearance::Dark, cx);
        cx.spawn(async move |view, cx| {
            let result = async { Ok((normal.await?, focused.await?)) }.await;
            let _ = view.update(cx, |view, cx| {
                view.html = Some(result);
                cx.notify();
            });
        }).detach();
        let row = cx.new(|cx| fixture::VoyageRow::new(spec, cx));
        cx.observe(&row, |_, _, cx| cx.notify()).detach();
        let focus = row.read(cx).focus.clone();
        let subscriptions = [
            cx.on_focus(&focus, window, |view, _, cx| {
                view.row.update(cx, |_, cx| cx.notify());
            }),
            cx.on_blur(&focus, window, |view, _, cx| {
                view.row.update(cx, |_, cx| cx.notify());
            }),
        ];
        Self { row, keys: cx.focus_handle(), html: None, _focus: subscriptions }
    }
}

impl Render for Parity {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = self.row.read(cx);
        let action_focus = row.focus.clone();
        let action_focused = action_focus.is_focused(window);
        let mut html_column = div().w(px(WIDTH)).child("HTML");
        match &self.html {
            Some(Ok((normal, focused))) => {
                let reference = if action_focused { focused } else { normal };
                html_column = html_column.child(labelled(
                    div().id("voyage-row-html").child(img(reference.image.clone()).w(px(WIDTH)).h(px(reference.height))),
                    Role::Group,
                    "HTML Voyage row",
                ));
            }
            Some(Err(error)) => html_column = html_column.child(error.clone()),
            None => {}
        }
        let mut native_column = div().w(px(WIDTH)).child("gpui").child(self.row.clone());
        if action_focused && row.invoked.is_none() {
            native_column = native_column.child(labelled(
                div().id("voyage-row-focus").child("Review Voyage focused"),
                Role::Status,
                "Review Voyage focused",
            ));
        }
        if let Some(operation) = &row.invoked {
            native_column = native_column.child(labelled(
                div().id("voyage-row-operation").child(operation.clone()),
                Role::Status,
                operation.clone(),
            ));
        }
        div().id("voyage-row-parity").track_focus(&self.keys)
            .on_key_down(move |event, window, cx| {
                if event.keystroke.key == "tab"
                    && event.keystroke.modifiers == gpui::Modifiers::none()
                    && !action_focus.is_focused(window)
                {
                    action_focus.focus(window, cx);
                    cx.stop_propagation();
                } else if crate::keymap::traverse(event, window, cx) {
                    cx.stop_propagation();
                }
            })
            .size_full().flex().justify_center().items_start().gap_4().p_4()
            .child(html_column).child(native_column)
    }
}

pub(super) fn make(window: &mut Window, cx: &mut gpui::App) -> Result<super::stage::Stage, String> {
    fixture::load_fonts(cx)?;
    let spec = ipc::decode("edited Voyage row", fixture::EDITED.as_bytes()).map_err(|why| why.to_string())?;
    let view = cx.new(|cx| Parity::new(spec, window, cx));
    let keys = view.read(cx).keys.clone();
    keys.focus(window, cx);
    Ok(super::stage::Stage {
        view: view.into(),
        focus: super::stage::Focus { keys: keys.clone(), within: keys },
    })
}
