//! End-to-end proof for the spec-backed Voyage row.

use std::io::Write;
use std::process::{Command, Stdio};

use gpui::{prelude::*, Context, Entity, Role, TestAppContext, Window};
use serde_json::Value;

use crate::labels::{label_root, LabelBook};
use crate::voyage_row_fixture::{load_fonts, VoyageRow, EDITED};

const ACTION: &str = "voyage-row.action";

struct Root(Entity<VoyageRow>);

impl Render for Root {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label_root(self.0.clone())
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
    assert_eq!(spec, ipc::decode::<Value>("embedded Voyage row fixture", EDITED.as_bytes()).unwrap());
    assert_eq!(spec["spec_version"], 1);
    assert_eq!(spec["parts"][ACTION]["keys"][0], "Enter");
    assert_eq!(
        spec["slots"]["trailing"]["children"][0],
        spec["parts"][ACTION]["instance_id"]
    );

    cx.update(|cx| {
        gpui_component::init(cx);
        load_fonts(cx).unwrap();
    });
    let row = cx.new(|cx| VoyageRow::new(spec, cx));
    let native = row.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Root(native));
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
