//! A block's fields, edited in place. What he sets is kept in the layout in force as values by block id
//! (`Layout::fields`), drawn at once and saved as any change is, so a hand edit or an agent's patch to layout.json
//! is drawn the same way. The panel is built from the kind's schema in blocks.json (`field_panel`); nothing here
//! knows one kind from another.

use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;

use gpui::{canvas, prelude::*, App, Bounds, Context, Div, Entity, FocusHandle, Pixels, Point, Stateful, Subscription, Window};
use gpui_component::input::{InputEvent, InputState};
use serde_json::Value;

use super::blocks::{schema, Input};
use super::Customise;
use crate::look::{token, Look};

/// A block's values by field name.
pub type Values = BTreeMap<String, Value>;

/// A block whose fields are open: which, where its panel stands, what it ships with, and the boxes its text and
/// number fields are typed in.
pub struct Editing {
    pub block: &'static str,
    pub kind: &'static str,
    pub at: Point<Pixels>,
    pub shipped: Values,
    boxes: Vec<(String, Entity<InputState>)>,
    _events: Vec<Subscription>,
}

impl Editing {
    pub fn input(&self, name: &str) -> Option<&Entity<InputState>> {
        self.boxes.iter().find(|(one, _)| one == name).map(|(_, input)| input)
    }
}

/// A block's shipped values, from its fields' names and values.
pub fn values<const N: usize>(pairs: [(&str, Value); N]) -> Values {
    pairs.into_iter().map(|(name, value)| (name.to_string(), value)).collect()
}

/// A value as a box or a locked field shows it.
pub fn text_of(value: &Value) -> String {
    match value {
        Value::String(text) => text.clone(),
        Value::Array(items) => items.iter().map(text_of).collect::<Vec<_>>().join(", "),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

impl Customise {
    pub fn editing(&self) -> Option<&Editing> {
        self.editing.as_ref()
    }

    /// What he set on `block`'s field `name` in the layout in force. None where it draws as shipped.
    pub fn field(&self, block: &str, name: &str) -> Option<&Value> {
        self.setup.layouts.current().fields.get(block)?.get(name)
    }

    /// `block`'s field as a string, his or `shipped`.
    pub fn text_field<'a>(&'a self, block: &str, name: &str, shipped: &'a str) -> &'a str {
        self.field(block, name).and_then(Value::as_str).unwrap_or(shipped)
    }

    /// `block`'s field as a yes or no, his or `shipped`.
    pub fn bool_field(&self, block: &str, name: &str, shipped: bool) -> bool {
        self.field(block, name).and_then(Value::as_bool).unwrap_or(shipped)
    }

    /// `block`'s field `name` set to `value`. The value it ships with, or none, takes his away.
    pub fn set_field(&mut self, block: &str, name: &str, value: Value, cx: &mut Context<Self>) {
        let shipped = self.editing.as_ref().filter(|open| open.block == block).and_then(|open| open.shipped.get(name)).cloned();
        self.change(
            |setup| {
                let fields = &mut setup.layouts.current_mut().fields;
                let own = fields.entry(block.to_string()).or_default();
                if value.is_null() || shipped.as_ref() == Some(&value) {
                    own.remove(name);
                } else {
                    own.insert(name.to_string(), value);
                }
                if own.is_empty() {
                    fields.remove(block);
                }
            },
            cx,
        );
    }

    /// Every field of `block` back as it ships, and its panel shut, so no box holds his old text.
    pub fn reset_fields(&mut self, block: &str, cx: &mut Context<Self>) {
        self.editing = None;
        self.change(|setup| _ = setup.layouts.current_mut().fields.remove(block), cx);
        cx.notify();
    }

    /// Open `block`'s fields beside `at`. Only while Customise is on.
    pub fn open_fields(&mut self, block: &'static str, kind: &'static str, shipped: Values, at: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(spec) = schema().kinds.get(kind).filter(|_| self.on) else { return };
        self.shut_fields(cx);
        self.renaming = None;
        let (mut boxes, mut events) = (Vec::new(), Vec::new());
        for (name, property) in &spec.schema.properties {
            if !matches!(property.input(name), Input::Text | Input::Number) {
                continue;
            }
            let now = self.field(block, name).or(shipped.get(name)).map(text_of).unwrap_or_default();
            let input = cx.new(|cx| InputState::new(window, cx).default_value(now));
            let named = name.clone();
            events.push(cx.subscribe_in(&input, window, move |this, _, event: &InputEvent, _, cx| {
                if matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    this.commit_box(&named, cx);
                }
            }));
            boxes.push((name.clone(), input));
        }
        if let Some((_, first)) = boxes.first() {
            first.update(cx, |input, cx| input.focus(window, cx));
        }
        self.editing = Some(Editing { block, kind, at, shipped, boxes, _events: events });
        cx.notify();
    }

    /// Keep what every box holds, then shut the panel.
    pub(super) fn shut_fields(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(open) = &self.editing else { return false };
        let names: Vec<String> = open.boxes.iter().map(|(name, _)| name.clone()).collect();
        for name in names {
            self.commit_box(&name, cx);
        }
        self.editing = None;
        cx.notify();
        true
    }

    /// Keep what `name`'s box holds. An empty box is the shipped value; a number that does not read changes nothing.
    fn commit_box(&mut self, name: &str, cx: &mut Context<Self>) {
        let Some(open) = &self.editing else { return };
        let Some(input) = open.input(name) else { return };
        let text = input.read(cx).value().trim().to_string();
        let block = open.block;
        let number = schema().kinds.get(open.kind).and_then(|kind| kind.schema.properties.get(name)).is_some_and(|property| property.input(name) == Input::Number);
        let value = match (number, text.is_empty()) {
            (_, true) => Value::Null,
            (true, false) => match text.parse::<f64>().ok().and_then(serde_json::Number::from_f64) {
                Some(number) => Value::Number(number),
                None => return,
            },
            (false, false) => Value::String(text),
        };
        self.set_field(block, name, value, cx);
    }
}

/// `element`, a block of `kind` with id `block`: while Customise is on, pressing it, or Enter on it where it takes
/// focus, opens its fields beside it. `shipped` is what each field draws when he has set nothing.
pub fn editable(element: Stateful<Div>, customise: &Entity<Customise>, block: &'static str, kind: &'static str, shipped: Values, focus: Option<&FocusHandle>, look: &Look, cx: &App) -> Stateful<Div> {
    if !customise.read(cx).on {
        return element;
    }
    let handle = customise.clone();
    let spot = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let seen = spot.clone();
    let (tint, lit) = (look.color(token::ACCENT_FAINT), look.color(token::ACCENT));
    element
        .relative()
        .cursor_pointer()
        .hover(move |style| style.bg(tint))
        .when_some(focus, |element, focus| element.track_focus(focus).focus_visible(move |style| style.border_color(lit)))
        .child(canvas(move |bounds, _, _| seen.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full())
        .on_click(move |_, window, cx| {
            cx.stop_propagation();
            handle.update(cx, |this, cx| this.open_fields(block, kind, shipped.clone(), spot.get().top_right(), window, cx));
        })
}
