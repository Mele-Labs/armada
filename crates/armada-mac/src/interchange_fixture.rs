//! End-to-end proof for the spec-backed Voyage row. Its action records a fixture operation.

use std::io::Write;
use std::process::{Command, Stdio};

use gpui::{div, prelude::*, Context, FocusHandle, Role, SharedString, TestAppContext, Window};
use serde_json::Value;

use crate::labels::{label_root, labelled, LabelBook};
use crate::look::ActiveLook;

const ACTION: &str = "voyage-row.action";
const LABEL: &str = "voyage-row.label";

struct VoyageRow {
    spec: Value,
    focus: FocusHandle,
    invoked: Option<String>,
}

impl Render for VoyageRow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let action = &self.spec["parts"][ACTION];
        let operation = action["operation"].as_str().unwrap().to_owned();
        let key = action["keys"][0].as_str().unwrap().to_ascii_lowercase();
        let mut button = div().id(ACTION).on_key_down(cx.listener(
            move |row, event: &gpui::KeyDownEvent, _, _| {
                if event.keystroke.key == key {
                    row.invoked = Some(operation.clone());
                }
            },
        ));
        if self.spec["focus"][0] == ACTION {
            button = button.track_focus(&self.focus);
        }
        let button = labelled(button, Role::Button, action["label"].as_str().unwrap().to_owned())
            .into_any_element();
        let text = SharedString::from(self.spec["parts"][LABEL]["text"].as_str().unwrap().to_owned());
        let background = self.spec["tokens"]["background"].as_str().unwrap();
        let mut row = div().flex().bg(cx.look().color_named(background).unwrap());
        if self.spec["slots"]["primary"]["children"][0] == action["instance_id"] {
            row = row.child(button).child(div().id(LABEL).child(text));
        } else {
            row = row.child(div().id(LABEL).child(text)).child(button);
        }
        label_root(row)
    }
}

fn exchange() -> Command {
    let mut command = Command::new("python3");
    command.arg(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/design/fixtures/voyage-row/exchange.py"
    ));
    command
}

#[gpui::test]
fn voyage_row_interchange_round_trip(cx: &mut TestAppContext) {
    let input = exchange().output().unwrap();
    assert!(input.status.success(), "{}", String::from_utf8_lossy(&input.stderr));
    let spec: Value = ipc::decode("Voyage row fixture", &input.stdout).unwrap();
    assert_eq!(spec["spec_version"], 1);
    assert_eq!(spec["parts"][ACTION]["keys"][0], "Enter");
    assert_eq!(
        spec["slots"]["trailing"]["children"][0],
        spec["parts"][ACTION]["instance_id"]
    );

    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
    });
    let (row, cx) = cx.add_window_view(move |_, cx| VoyageRow {
        spec,
        focus: cx.focus_handle(),
        invoked: None,
    });
    cx.run_until_parked();
    cx.update(|window, cx| {
        cx.global::<LabelBook>()
            .find(window.window_handle().window_id(), Role::Button, "Review Voyage")
            .expect("the edited action is drawn");
        row.read(cx).focus.clone().focus(window, cx);
    });
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    let exported = cx.update(|_, cx| {
        let rendered = row.read(cx);
        assert_eq!(rendered.invoked.as_deref(), Some("voyage.review"));
        serde_json::to_vec(&rendered.spec).unwrap()
    });

    let mut verification = exchange().arg("verify").stdin(Stdio::piped()).spawn().unwrap();
    verification.stdin.take().unwrap().write_all(&exported).unwrap();
    assert!(verification.wait().unwrap().success());
}
