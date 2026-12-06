//! A block's fields edited in a window: the panel its schema builds, and what it keeps in layout.json.

use gpui::{div, prelude::*, Bounds, Context, Entity, Modifiers, Pixels, Role, TestAppContext, VisualTestContext, Window};
use serde_json::{json, Value};

use crate::customise::tokens::app_look;
use crate::customise::{Customise, Setup, Store, Unread, LAYOUTS_FILE};
use crate::labels::{label_root, LabelBook};
use crate::ready::ReadyCard;
use crate::words;

struct Root {
    card: Entity<ReadyCard>,
    customise: Entity<Customise>,
}

impl Render for Root {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = app_look(cx);
        label_root(div().size_full().child(self.card.clone()).children(super::draw(&self.customise, &look, cx)))
    }
}

fn found(role: Role, name: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    cx.update(|window, cx| cx.try_global::<LabelBook>()?.find(window.window_handle().window_id(), role, name).map(|drawn| drawn.bounds))
}

/// A ready card in a window with Customise on, saving to a folder of its own.
fn window<'a>(name: &str, cx: &'a mut TestAppContext) -> (Entity<Customise>, std::path::PathBuf, &'a mut VisualTestContext) {
    cx.update(|cx| {
        gpui_component::init(cx);
        crate::look::init(cx);
    });
    let dir = std::env::temp_dir().join(format!("armada-mac-fields-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let customise = cx.new(|cx| Customise::new(Some(Store::in_folder(dir.clone())), Setup::shipped(), None, Unread::new(), cx));
    let held = customise.clone();
    let (_, cx) = cx.add_window_view(move |_, cx| Root { card: cx.new(|cx| ReadyCard::new(held.clone(), cx)), customise: held });
    customise.update(cx, |this, cx| this.toggle(cx));
    cx.run_until_parked();
    (customise, dir, cx)
}

fn press(role: Role, name: &str, cx: &mut VisualTestContext) {
    let at = found(role, name, cx).unwrap_or_else(|| panic!("{name} is drawn"));
    cx.simulate_click(at.center(), Modifiers::none());
    cx.run_until_parked();
}

fn layout_in_force(dir: &std::path::Path) -> Value {
    let file: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(LAYOUTS_FILE)).expect("layout.json is written")).expect("it reads");
    file["layouts"].as_array().and_then(|all| all.iter().find(|one| one["name"] == file["current"]).cloned()).expect("the layout in force")
}

#[gpui::test]
fn fields_a_pressed_button_opens_its_schema_beside_it_and_a_locked_field_takes_no_input(cx: &mut TestAppContext) {
    let (_, _, cx) = window("panel", cx);
    let looks_good = found(Role::Button, words::get("ready.looks_good"), cx).expect("Looks good is drawn");
    press(Role::Button, words::get("ready.looks_good"), cx);
    let title = format!("{} {}", words::get("fields.title"), words::get("ready.looks_good"));
    let panel = found(Role::Dialog, &title, cx).expect("its panel opens");
    assert!(panel.origin.x >= looks_good.right(), "beside the button: {panel:?} {looks_good:?}");
    assert!(found(Role::TextInput, words::get("field.label"), cx).is_some(), "the label is a text box");
    assert!(found(Role::RadioGroup, words::get("field.colour"), cx).is_some(), "the colour is a pick of hues");
    assert!(found(Role::Label, words::get("field.does"), cx).is_some(), "what it does is shown");
    assert!(found(Role::TextInput, words::get("field.does"), cx).is_none(), "and has no box");
    assert!(found(Role::Image, words::get("fields.locked"), cx).is_some(), "with a lock");
}

#[gpui::test]
fn fields_an_edit_is_kept_in_layout_json_by_block_id_and_reset_clears_it(cx: &mut TestAppContext) {
    let (customise, dir, cx) = window("kept", cx);
    press(Role::Button, words::get("ready.looks_good"), cx);
    customise.update(cx, |this, cx| this.set_field("ready.looks_good", "label", json!("Ship"), cx));
    press(Role::RadioButton, words::get("hue.status-running"), cx);
    assert_eq!(layout_in_force(&dir)["fields"], json!({"ready.looks_good": {"label": "Ship", "colour": "status-running"}}));

    customise.update(cx, |this, cx| this.reset_layout(cx));
    cx.run_until_parked();
    assert!(customise.read_with(cx, |this, _| this.setup().layouts.current().fields.is_empty()), "Reset in the template clears them");
    assert!(layout_in_force(&dir).get("fields").is_none(), "and the file no longer holds them");
}

#[gpui::test]
fn fields_a_hand_patch_to_layout_json_is_taken_in_without_a_build(cx: &mut TestAppContext) {
    let (customise, dir, cx) = window("patch", cx);
    customise.update(cx, |this, cx| this.set_field("ready.looks_good", "key", json!("s"), cx));
    cx.run_until_parked();
    let path = dir.join(LAYOUTS_FILE);
    let mut file: Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("layout.json is written")).expect("it reads");
    let current = file["current"].clone();
    for layout in file["layouts"].as_array_mut().expect("layouts") {
        if layout["name"] == current {
            layout["fields"] = json!({"ready.looks_good": {"label": "Ship"}});
        }
    }
    std::fs::write(&path, serde_json::to_string_pretty(&file).expect("it writes")).expect("the patch is written");
    customise.update(cx, |this, cx| this.reread(cx));
    cx.run_until_parked();
    assert_eq!(customise.read_with(cx, |this, _| this.field("ready.looks_good", "label").cloned()), Some(json!("Ship")));
    assert_eq!(customise.read_with(cx, |this, _| this.field("ready.looks_good", "key").cloned()), None, "the patch is the whole of what it holds");
}
