//! The window's blocks and slots as `blocks.json` declares them: each kind's fields as a JSON Schema, a `readOnly`
//! field locked, with its home rule, and each slot's kinds and home. [`accepts`] is the one rule every move asks.
//! No window here.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

const SHIPPED: &str = include_str!("../../blocks.json");

#[derive(Clone, Debug, Default, Deserialize)]
pub struct Schema {
    #[serde(default)]
    pub kinds: BTreeMap<String, KindSpec>,
    #[serde(default)]
    pub slots: BTreeMap<String, SlotSpec>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct KindSpec {
    /// Kept in the slots of the home it ships in.
    #[serde(default)]
    pub confined: bool,
    /// A JSON Schema of the kind's fields. Only `properties`, and each one's `type`, `readOnly` and `items.enum`,
    /// are read: enough to choose the input a field is edited with ([`Property::input`]). Nothing validates a value.
    pub schema: KindSchema,
}

#[derive(Clone, Debug, Deserialize)]
pub struct KindSchema {
    #[serde(default)]
    pub properties: BTreeMap<String, Property>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Property {
    /// Locked: it stays as shipped.
    #[serde(default, rename = "readOnly")]
    pub read_only: bool,
    /// `string`, `boolean`, `number` or `array`.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    #[serde(default)]
    pub items: Option<Items>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct Items {
    /// The values an array may hold, where it names them.
    #[serde(default, rename = "enum")]
    pub choices: Vec<String>,
}

/// How a field is edited, by its schema alone: no kind has code of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input<'a> {
    /// `readOnly`: its value, a lock, and no input.
    Locked,
    Text,
    Number,
    Toggle,
    /// A string field named `colour`: one of the theme's state hues.
    Colour,
    /// An array whose items name their values: each one on or off.
    Choices(&'a [String]),
    /// Anything else: its value, shown.
    Shown,
}

impl Property {
    pub fn input(&self, name: &str) -> Input<'_> {
        match (self.read_only, self.kind.as_deref(), name) {
            (true, _, _) => Input::Locked,
            (false, Some("string"), "colour") => Input::Colour,
            (false, Some("string"), _) => Input::Text,
            (false, Some("number"), _) => Input::Number,
            (false, Some("boolean"), _) => Input::Toggle,
            (false, Some("array"), _) => match &self.items {
                Some(items) if !items.choices.is_empty() => Input::Choices(&items.choices),
                _ => Input::Shown,
            },
            _ => Input::Shown,
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct SlotSpec {
    pub home: String,
    /// The kinds it takes. A slot's `holds`, how many it has room for, is for swap, which nothing reads yet.
    pub takes: Vec<String>,
}

/// One block as a move sees it: its kind, and the home of the slot it ships in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Block {
    pub kind: &'static str,
    pub home: &'static str,
}

impl KindSpec {
    /// Each field by name, with whether he may change it.
    pub fn fields(&self) -> Vec<(&str, bool)> {
        self.schema.properties.iter().map(|(id, property)| (id.as_str(), !property.read_only)).collect()
    }
}

impl Schema {
    fn read(text: &str) -> Result<Schema, String> {
        let schema: Schema = ipc::decode("block schema", text.as_bytes()).map_err(|why| why.to_string())?;
        for (id, slot) in &schema.slots {
            if let Some(kind) = slot.takes.iter().find(|kind| !schema.kinds.contains_key(*kind)) {
                return Err(format!("slot {id} takes {kind}, which is no kind"));
            }
        }
        Ok(schema)
    }

    /// Whether `slot` takes `block`: the slot takes its kind, and a confined kind stays in its home.
    pub fn accepts(&self, slot: &str, block: Block) -> bool {
        let (Some(slot), Some(kind)) = (self.slots.get(slot), self.kinds.get(block.kind)) else { return false };
        slot.takes.iter().any(|one| one == block.kind) && (!kind.confined || slot.home == block.home)
    }
}

/// The schema Armada ships. One that does not read is logged and refuses every move.
pub fn schema() -> &'static Schema {
    static SCHEMA: OnceLock<Schema> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        Schema::read(SHIPPED).unwrap_or_else(|why| {
            crate::log::warn("blocks.json does not read, so nothing moves", [("why", why.into())]);
            Schema::default()
        })
    })
}

pub fn accepts(slot: &str, block: Block) -> bool {
    schema().accepts(slot, block)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANSWER: Block = Block { kind: "button", home: "ready" };

    #[test]
    fn blocks_the_shipped_schema_reads_with_each_kind_s_fields() {
        let schema = Schema::read(SHIPPED).expect("blocks.json reads");
        let fields = |kind: &str| schema.kinds[kind].fields().into_iter().map(|(id, edit)| (id.to_string(), edit)).collect::<Vec<_>>();
        let button = fields("button");
        for (id, edit) in [("label", true), ("colour", true), ("key", true), ("does", false)] {
            assert!(button.contains(&(id.to_string(), edit)), "{id} {button:?}");
        }
        assert!(fields("composer").contains(&("text_box".to_string(), false)));
        assert!(fields("thread").contains(&("messages".to_string(), false)));
        assert!(fields("card").contains(&("header".to_string(), true)));
    }

    #[test]
    fn blocks_each_field_is_edited_by_its_schema_and_a_locked_one_has_no_input() {
        let schema = Schema::read(SHIPPED).expect("blocks.json reads");
        let input = |kind: &str, name: &str| schema.kinds[kind].schema.properties[name].input(name);
        assert_eq!(input("button", "label"), Input::Text);
        assert_eq!(input("button", "colour"), Input::Colour);
        assert_eq!(input("button", "does"), Input::Locked);
        assert_eq!(input("card", "header"), Input::Text);
        assert_eq!(input("card", "body"), Input::Locked);
        assert_eq!(input("thread", "name_shown"), Input::Toggle);
        assert_eq!(input("thread", "messages"), Input::Locked);
        assert!(matches!(input("thread", "reactions"), Input::Choices(choices) if choices.iter().any(|one| one == "thumbs-up")));
        assert_eq!(input("composer", "height"), Input::Number);
        assert_eq!(input("document", "blocks"), Input::Shown);
    }

    #[test]
    fn blocks_a_button_fits_its_row_and_its_more() {
        assert!(accepts("ready.answers", ANSWER));
        assert!(accepts("ready.more", ANSWER));
    }

    #[test]
    fn blocks_a_composer_is_refused_by_more() {
        let composer = Block { kind: "composer", home: "app" };
        assert!(!accepts("ready.more", composer));
        assert!(accepts("pane", composer));
    }

    #[test]
    fn blocks_the_thread_refuses_every_block() {
        for kind in ["button", "composer", "panel", "thread", "card", "document"] {
            assert!(!accepts("thread", Block { kind, home: "thread" }), "{kind}");
        }
    }

    #[test]
    fn blocks_a_card_s_button_is_refused_by_the_app_s_slots_by_its_home() {
        assert!(!accepts("rail.buttons", ANSWER));
        assert!(accepts("rail.buttons", Block { kind: "button", home: "app" }));
        let card = Block { kind: "card", home: "window" };
        assert!(accepts("window.cards", card) && accepts("ready.cards", card));
        assert!(!accepts("ready.more", card), "a card is no button");
    }

    #[test]
    fn blocks_an_unknown_slot_or_kind_is_refused_and_a_slot_naming_no_kind_does_not_read() {
        assert!(!accepts("nowhere", ANSWER));
        assert!(!accepts("ready.more", Block { kind: "spaceship", home: "ready" }));
        let why = Schema::read(r#"{ "slots": { "row": { "home": "a", "takes": ["spaceship"] } } }"#).expect_err("refused");
        assert!(why.contains("spaceship"), "{why}");
    }
}
