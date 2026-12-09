//! The Voyage row renderer shared by the Mac proof and Bridge's parity walk.

use std::borrow::Cow;
use std::collections::BTreeMap;

use gpui::{div, prelude::*, px, Rgba, Context, FocusHandle, FontWeight, Hsla, Pixels, Role, SharedString, Window};
use serde_json::Value;

use crate::labels::labelled;

const ACTION: &str = "voyage-row.action";
const LABEL: &str = "voyage-row.label";
pub const REVIEW_WIDTH: f32 = 360.;
pub const CSS: &str = include_str!("../design/fixtures/voyage-row/row.css");
pub const EDITED: &str = include_str!("../design/fixtures/voyage-row/edited.json");

pub fn load_fonts(cx: &mut gpui::App) -> Result<(), String> {
    const MONA: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/mona-sans.ttf"));
    const COMMISSIONER: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/commissioner.ttf"));
    cx.text_system().add_fonts(vec![Cow::Borrowed(MONA), Cow::Borrowed(COMMISSIONER)])
        .map_err(|why| why.to_string())
}

pub struct VoyageRow {
    pub spec: Value,
    pub focus: FocusHandle,
    pub invoked: Option<String>,
    tokens: BTreeMap<&'static str, &'static str>,
}

impl VoyageRow {
    pub fn new(spec: Value, cx: &mut Context<Self>) -> Self {
        let tokens = CSS.lines().filter_map(|line| {
            let (name, value) = line.trim().strip_prefix("--")?.split_once(':')?;
            Some((name, value.trim().strip_suffix(';')?))
        }).collect();
        Self { spec, focus: cx.focus_handle(), invoked: None, tokens }
    }

    fn color(&self, name: &str) -> Hsla {
        self.tokens.get(name).and_then(|value| Rgba::try_from(*value).ok())
            .map(Into::into).unwrap_or_default()
    }

    fn weight(&self, name: &str) -> FontWeight {
        self.tokens.get(name).and_then(|value| value.parse().ok()).map(FontWeight).unwrap_or_default()
    }

    fn length(&self, name: &str) -> Pixels {
        self.tokens.get(name).and_then(|value| value.strip_suffix("px"))
            .and_then(|value| value.parse().ok()).map_or(Pixels::ZERO, px)
    }
}

impl Render for VoyageRow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let action = &self.spec["parts"][ACTION];
        let operation = action["operation"].as_str().unwrap_or_default().to_owned();
        let key = action["keys"][0].as_str().unwrap_or_default().to_ascii_lowercase();
        let action_name = SharedString::from(action["label"].as_str().unwrap_or_default().to_owned());
        let action_text = SharedString::from(action["text"].as_str().unwrap_or_default().to_owned());
        let mut button = div().id(ACTION)
            .flex().items_center().justify_center().flex_none()
            .h(self.length("action-height")).px(self.length("action-padding"))
            .rounded(self.length("action-radius")).border(self.length("focus-width"))
            .border_color(if self.focus.is_focused(window) { self.color("on-primary") } else { Hsla::default() })
            .bg(self.color("primary")).text_color(self.color("on-primary"))
            .font_family("Voyage Action").font_weight(self.weight("row-font-weight"))
            .text_size(self.length("action-size")).line_height(self.length("action-line"))
            .child(action_text)
            .on_click(cx.listener({
                let operation = operation.clone();
                move |row, _, window, cx| {
                    row.focus.focus(window, cx);
                    row.invoked = Some(operation.clone());
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(move |row, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == key {
                    row.invoked = Some(operation.clone());
                    cx.notify();
                }
            }));
        if self.spec["focus"][0] == ACTION {
            button = button.track_focus(&self.focus).tab_stop(true);
        }
        let button = labelled(button, Role::Button, action_name);
        let text = SharedString::from(self.spec["parts"][LABEL]["text"].as_str().unwrap_or_default().to_owned());
        let label = div().id(LABEL).child(text);
        let background = self.spec["tokens"]["background"].as_str().unwrap_or_default();
        let row = div().flex().items_center().gap(self.length("row-gap")).p(self.length("row-padding"))
            .rounded(self.length("row-radius")).border(self.length("row-hairline"))
            .border_color(self.color("outline-variant")).bg(self.color(background)).text_color(self.color("fg"))
            .font_family("Voyage Label").font_weight(self.weight("row-font-weight"))
            .text_size(self.length("label-size")).line_height(self.length("label-line"));
        if self.spec["slots"]["primary"]["children"][0] == action["instance_id"] {
            row.child(button).child(label)
        } else {
            row.justify_between().child(label).child(button)
        }
    }
}
