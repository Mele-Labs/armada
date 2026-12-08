//! A block's field panel, beside the block that was pressed: one row per field of its kind's schema in blocks.json,
//! each with the input its type chooses (`Property::input`). A locked field shows its value and a lock, never an
//! input. The window draws it over everything else.

use gpui::{anchored, deferred, div, prelude::*, AnyElement, App, Div, Entity, FontWeight, Role, SharedString};
use gpui_component::input::Input as TextBox;
use serde_json::Value;

use super::blocks::{schema, Input};
use super::fields::text_of;
use super::kit::{icon, tip};
use super::tokens::TYPE_LABEL_SIZE;
use super::Customise;
use crate::labels::labelled;
use crate::look::{token, Look};
use crate::{prefs, words};

#[cfg(test)]
mod tests;

/// The word for field `name`, or the name itself where words.toml has none.
pub fn word_of(name: &'static str) -> &'static str {
    words::find(&format!("field.{name}")).unwrap_or(name)
}

fn id(part: &str, name: &str) -> SharedString {
    SharedString::from(format!("field-{part}-{name}"))
}

/// The open block's panel, or None while no block's fields are open.
pub fn draw(customise: &Entity<Customise>, look: &Look, cx: &App) -> Option<AnyElement> {
    let state = customise.read(cx);
    let open = state.editing()?;
    let spec = schema().kinds.get(open.kind)?;
    let block = open.block;
    let mut rows = Vec::new();
    for (name, property) in &spec.schema.properties {
        let name = name.as_str();
        let value = state.field(block, name).or(open.shipped.get(name)).cloned().unwrap_or(Value::Null);
        let word = word_of(name);
        let control = match property.input(name) {
            Input::Locked => locked(name, &value, word, look),
            Input::Text | Input::Number => match open.input(name) {
                Some(input) => labelled(div().id(id("box", name)).rounded(look.length(token::RADIUS_SM)).border(look.length(token::BORDER_WIDTH)).border_color(look.color(token::BORDER_DEFAULT)).bg(look.color(token::BG_BASE)).child(TextBox::new(input).appearance(false)), Role::TextInput, word).into_any_element(),
                None => shown(&value, look).into_any_element(),
            },
            Input::Toggle => toggle(customise, block, name, value.as_bool().unwrap_or(false), word, look),
            Input::Colour => hues(customise, block, name, value.as_str(), word, look),
            Input::Choices(choices) => choices_of(customise, block, name, &value, choices, word, look),
            Input::Shown => shown(&value, look).into_any_element(),
        };
        let label = div().flex_none().w(look.length(token::SPACE_12) * 2.).truncate().text_color(look.color(token::FG_MUTED)).child(word);
        rows.push(div().flex().items_center().gap(look.length(token::SPACE_2)).min_h(look.length(token::H_CONTROL_SM)).child(label).child(div().flex_1().min_w_0().child(control)));
    }
    let own = state.setup().layouts.current().fields.contains_key(block);
    let resetting = customise.clone();
    let reset = own.then(|| {
        let press = div()
            .id("fields-reset")
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .cursor_pointer()
            .hover({
                let hover = look.color(token::BG_HOVER);
                move |style| style.bg(hover)
            })
            .child(icon(look, "rotate-ccw", look.color(token::FG_MUTED)))
            .child(words::get("fields.reset"))
            .tooltip(tip(words::get("fields.reset_tip")))
            .on_click(move |_, _, cx| resetting.update(cx, |this, cx| this.reset_fields(block, cx)));
        labelled(press, Role::Button, words::get("fields.reset"))
    });
    let closing = customise.clone();
    let title = format!("{} {}", words::get("fields.title"), words::get(block));
    let card = div()
        .id("fields")
        .flex()
        .flex_col()
        .gap(look.length(token::SPACE_2))
        .ml(look.length(token::SPACE_2))
        .w(look.length(token::W_TOOLTIP))
        .p(look.length(token::SPACE_3))
        .rounded(look.length(token::RADIUS_LG))
        .bg(look.color(token::SURFACE_FLOATING))
        .border(look.length(token::BORDER_WIDTH))
        .border_color(look.color(token::BORDER_DEFAULT))
        .shadow(look.shadows(token::SHADOW_OVERLAY))
        .text_size(look.length(TYPE_LABEL_SIZE))
        .on_mouse_down_out(move |_, _, cx| closing.update(cx, |this, cx| this.close(cx)))
        .child(div().flex().items_center().gap(look.length(token::SPACE_2)).child(div().flex_1().min_w_0().truncate().font_weight(FontWeight(look.number(token::WEIGHT_HEADING))).child(title.clone())).children(reset))
        .children(rows);
    let at = open.at;
    Some(deferred(anchored().position(at).snap_to_window().child(labelled(card, Role::Dialog, title))).with_priority(1).into_any_element())
}

fn shown(value: &Value, look: &Look) -> Div {
    div().truncate().text_color(look.color(token::FG_MUTED)).child(text_of(value))
}

/// A locked field: its value and a lock that says why there is nothing to change.
fn locked(name: &str, value: &Value, word: &'static str, look: &Look) -> AnyElement {
    let muted = look.color(token::FG_MUTED);
    let lock = div().id(id("lock", name)).flex_none().child(icon(look, "lock", muted)).tooltip(tip(words::get("fields.locked_tip")));
    let line = div().id(id("locked", name)).tooltip(tip(text_of(value))).flex().items_center().gap(look.length(token::SPACE_1)).child(div().flex_1().min_w_0().truncate().text_color(muted).child(text_of(value))).child(labelled(lock, Role::Image, words::get("fields.locked")));
    labelled(line, Role::Label, word).into_any_element()
}

/// A yes or no field: pressed, it flips.
fn toggle(customise: &Entity<Customise>, block: &'static str, name: &'static str, on: bool, word: &'static str, look: &Look) -> AnyElement {
    let customise = customise.clone();
    let (glyph, said, ink) = if on { ("toggle-right", "fields.shown", token::ACCENT) } else { ("toggle-left", "fields.hidden", token::FG_MUTED) };
    let press = super::kit::interactive(div().id(id("toggle", name)), look)
        .flex()
        .items_center()
        .gap(look.length(token::SPACE_1))
        .cursor_pointer()
        .hover({ let ink = look.color(token::ACCENT); move |style| style.text_color(ink) })
        .child(icon(look, glyph, look.color(ink)))
        .child(words::get(said))
        .on_click(move |_, _, cx| customise.update(cx, |this, cx| this.set_field(block, name, Value::Bool(!on), cx)));
    labelled(press, Role::Switch, word).into_any_element()
}

/// A colour field: the theme's state hues, the one he chose ringed. Pressing it again goes back to the shipped one.
fn hues(customise: &Entity<Customise>, block: &'static str, name: &'static str, chosen: Option<&str>, word: &'static str, look: &Look) -> AnyElement {
    let ring = look.color(token::FG_DEFAULT);
    let swatches = prefs::get().fields.hues.iter().map(|hue| {
        let picked = chosen == Some(hue.as_str());
        let said = words::find(&format!("hue.{hue}")).unwrap_or(hue.as_str());
        let colour = look.color_named(hue).unwrap_or_else(|_| look.unknown_marker());
        let customise = customise.clone();
        let next = if picked { Value::Null } else { Value::String(hue.clone()) };
        let swatch = super::kit::interactive(div().id(id(hue, name)), look)
            .flex_none()
            .size(look.length(token::SPACE_4))
            .rounded(look.length(token::SPACE_4))
            .bg(colour)
            .cursor_pointer()
            .hover({ let edge = look.length(token::BORDER_WIDTH); move |style| style.border_color(ring).border(edge) })
            .when(picked, |one| one.border(look.length(token::BORDER_WIDTH) * 2.).border_color(ring))
            .tooltip(tip(said))
            .on_click(move |_, _, cx| customise.update(cx, |this, cx| this.set_field(block, name, next.clone(), cx)));
        labelled(swatch, Role::RadioButton, said)
    });
    labelled(div().id(id("hues", name)).flex().items_center().gap(look.length(token::SPACE_2)).children(swatches), Role::RadioGroup, word).into_any_element()
}

/// An array field whose values the schema names: each one on or off, kept in the schema's order.
fn choices_of(customise: &Entity<Customise>, block: &'static str, name: &'static str, value: &Value, choices: &'static [String], word: &'static str, look: &Look) -> AnyElement {
    let held: Vec<&str> = value.as_array().map(|items| items.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let chips = choices.iter().map(|choice| {
        let on = held.contains(&choice.as_str());
        let said = words::find(&format!("reaction.{choice}")).unwrap_or(choice.as_str());
        let next: Vec<Value> = choices.iter().filter(|one| if *one == choice { !on } else { held.contains(&one.as_str()) }).map(|one| Value::String(one.clone())).collect();
        let customise = customise.clone();
        let ink = look.color(if on { token::ACCENT } else { token::FG_SUBTLE });
        let chip = super::kit::interactive(div().id(id(choice, name)), look)
            .flex()
            .items_center()
            .justify_center()
            .size(look.length(token::H_CONTROL_SM))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(if on { token::ACCENT } else { token::BORDER_SUBTLE }))
            .cursor_pointer()
            .hover({ let hover = look.color(token::BG_HOVER); move |style| style.bg(hover) })
            .child(icon(look, choice, ink))
            .tooltip(tip(said))
            .on_click(move |_, _, cx| customise.update(cx, |this, cx| this.set_field(block, name, Value::Array(next.clone()), cx)));
        labelled(chip, Role::CheckBox, said)
    });
    labelled(div().id(id("choices", name)).flex().items_center().gap(look.length(token::SPACE_1)).children(chips), Role::Group, word).into_any_element()
}
