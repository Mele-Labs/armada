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
use fixture::REVIEW_WIDTH as WIDTH;

pub(super) static STEPS: &[Step] = &[
    step("Compare the label, spacing, background and trailing action in WebKit HTML and the Mac app.", Verb::Look, "heading", "WebKit HTML"),
    step("Tab to Review Voyage and compare the dark outline on both amber buttons.", Verb::Key("tab"), "status", "Review Voyage focused"),
    step("Press Enter to activate Review Voyage.", Verb::Key("enter"), "status", "Review Voyage activated"),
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
        let mut html_column = div().w(px(WIDTH));
        match &self.html {
            Some(Ok((normal, focused))) => {
                let reference = if action_focused { focused } else { normal };
                html_column = html_column
                    .child(labelled(
                        div().id("voyage-row-html-heading").child("WebKit HTML"),
                        Role::Heading,
                        "WebKit HTML",
                    ))
                    .child(img(reference.image.clone()).w(px(WIDTH)).h(px(reference.height)));
            }
            Some(Err(error)) => html_column = html_column.child(error.clone()),
            None => {}
        }
        let native_heading = div().id("voyage-row-native-heading").child("Mac app (gpui)");
        let native_heading = if action_focused && row.invoked.is_none() {
            labelled(native_heading, Role::Status, "Review Voyage focused")
        } else {
            labelled(native_heading, Role::Heading, "Mac app (gpui)")
        };
        let mut native_column = div().w(px(WIDTH)).child(native_heading).child(self.row.clone());
        if row.invoked.as_deref() == Some("voyage.review") {
            native_column = native_column.child(labelled(
                div().id("voyage-row-operation").child("Review Voyage activated"),
                Role::Status,
                "Review Voyage activated",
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
