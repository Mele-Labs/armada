//! A named layout is the dock's own dump, a `DockAreaState`: splits with their sizes in points, tab groups, and
//! modules named by id at the leaves. The dock moves and resizes; this keeps what it dumped under a name, beside
//! what the dock has no place for: the order and hiding of each module's buttons, which blocks each slot holds,
//! and the field values he set on a block.
//!
//! layout.json is JSON, as block documents are, so an agent can patch a slot by its id. The dump is written as a
//! [`Node`] tree a person can edit by hand, which reads more plainly than the dock's own shape.

use std::collections::BTreeMap;

use gpui::{px, Axis};
use gpui_base::dock::{DockAreaState, PanelInfo, PanelState};
use serde::{Deserialize, Serialize};

/// The layouts Armada ships, `Default` and `Wide`.
const SHIPPED: &str = include_str!("../../../layout.json");

/// A module's buttons as the person arranged them: their order, and which are hidden. A button the lists do not
/// name keeps its own place after the ones they do.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Buttons {
    #[serde(default)]
    pub order: Vec<String>,
    #[serde(default)]
    pub hidden: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layout {
    pub name: String,
    #[serde(with = "tree")]
    pub dock: DockAreaState,
    #[serde(default)]
    pub buttons: BTreeMap<String, Buttons>,
    /// Each slot he changed, by id, with its blocks in order. A slot it does not name holds what it ships with.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub slots: BTreeMap<String, Vec<String>>,
    /// Each block he edited, by id, with the values he set by field name, as its kind's schema in blocks.json
    /// names them. A field it does not name draws as shipped.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub fields: BTreeMap<String, BTreeMap<String, serde_json::Value>>,
}

/// Every named layout and the one in force.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layouts {
    pub current: String,
    pub layouts: Vec<Layout>,
}

impl Layouts {
    pub fn shipped() -> Layouts {
        ipc::decode("shipped layouts", SHIPPED.as_bytes()).expect("layout.json is the shape Layouts reads")
    }

    pub fn current(&self) -> &Layout {
        self.layouts.iter().find(|one| one.name == self.current).or(self.layouts.first()).expect("a setup holds a layout")
    }

    pub fn current_mut(&mut self) -> &mut Layout {
        let at = self.layouts.iter().position(|one| one.name == self.current).unwrap_or(0);
        &mut self.layouts[at]
    }

    /// The layout after the one in force, round to the first.
    pub fn next(&mut self) {
        let at = self.layouts.iter().position(|one| one.name == self.current).map_or(0, |at| (at + 1) % self.layouts.len());
        self.current = self.layouts[at].name.clone();
    }
}

/// Every module a dumped layout holds, in drawing order. The dock's own containers are left out.
pub fn modules(state: &DockAreaState) -> Vec<String> {
    fn walk(panel: &PanelState, found: &mut Vec<String>) {
        if panel.children.is_empty() && !CONTAINERS.contains(&panel.panel_name.as_str()) {
            found.push(panel.panel_name.clone());
        }
        panel.children.iter().for_each(|child| walk(child, found));
    }
    let mut found = Vec::new();
    walk(&state.center, &mut found);
    for dock in [&state.left_dock, &state.right_dock, &state.bottom_dock].into_iter().flatten() {
        walk(dock.panel(), &mut found);
    }
    found
}

/// The names the dock writes for its splits and tab groups.
const CONTAINERS: [&str; 2] = ["StackPanel", "TabPanel"];

/// One place in a layout as layout.json writes it: a split, a tab group, or a module on its own.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Node {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub module: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<Split>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sizes: Vec<f32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<String>,
    #[serde(default, skip_serializing_if = "is_first")]
    pub active: usize,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Split {
    /// Side by side.
    Row,
    /// One above another.
    Column,
}

fn is_first(at: &usize) -> bool {
    *at == 0
}

impl Node {
    fn of(panel: &PanelState) -> Result<Node, String> {
        match (&panel.info, panel.panel_name.as_str()) {
            (PanelInfo::Stack { sizes, axis }, _) => Ok(Node {
                split: Some(if *axis == 0 { Split::Row } else { Split::Column }),
                sizes: sizes.iter().map(|size| f32::from(*size)).collect(),
                children: panel.children.iter().map(Node::of).collect::<Result<_, _>>()?,
                ..Node::default()
            }),
            (PanelInfo::Tabs { active_index }, _) => Ok(Node { tabs: panel.children.iter().map(|child| child.panel_name.clone()).collect(), active: *active_index, ..Node::default() }),
            (PanelInfo::Panel(info), name) if info.is_null() && panel.children.is_empty() => Ok(Node { module: Some(name.to_string()), ..Node::default() }),
            (_, name) => Err(format!("{name} holds what layout.json cannot write")),
        }
    }

    fn state(&self) -> Result<PanelState, String> {
        match (&self.module, self.split, self.tabs.is_empty()) {
            (Some(module), None, true) if self.children.is_empty() => Ok(PanelState::new(module.clone())),
            (None, Some(split), true) => {
                if self.sizes.len() != self.children.len() {
                    return Err("a split needs one size for each place in it".to_string());
                }
                let axis = match split {
                    Split::Row => Axis::Horizontal,
                    Split::Column => Axis::Vertical,
                };
                let mut state = PanelState::new(CONTAINERS[0]);
                state.info = PanelInfo::stack(self.sizes.iter().map(|size| px(*size)).collect(), axis);
                for child in &self.children {
                    state.add_child(child.state()?);
                }
                Ok(state)
            }
            (None, None, false) if self.children.is_empty() => {
                if self.active >= self.tabs.len() {
                    return Err("a tab group's active tab is past its last".to_string());
                }
                let mut state = PanelState::new(CONTAINERS[1]);
                state.info = PanelInfo::tabs(self.active);
                for module in &self.tabs {
                    state.add_child(PanelState::new(module.clone()));
                }
                Ok(state)
            }
            _ => Err("a place is one of a module, a split with children, or tabs".to_string()),
        }
    }
}

/// A layout's dock, read and written as a [`Node`] tree.
mod tree {
    use serde::{de::Error as _, ser::Error as _, Deserialize, Deserializer, Serialize, Serializer};

    use super::{DockAreaState, Node};

    pub fn serialize<S: Serializer>(dock: &DockAreaState, to: S) -> Result<S::Ok, S::Error> {
        if dock.left_dock.is_some() || dock.right_dock.is_some() || dock.bottom_dock.is_some() {
            return Err(S::Error::custom("layout.json keeps no side docks"));
        }
        Node::of(&dock.center).map_err(S::Error::custom)?.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<DockAreaState, D::Error> {
        let center = Node::deserialize(from)?.state().map_err(D::Error::custom)?;
        Ok(DockAreaState { center, ..DockAreaState::default() })
    }
}

/// `shipped` in the order a layout keeps, each with whether it is hidden. A hidden one keeps its place when
/// `with_hidden`, as Customise draws it, and is left out otherwise.
pub fn arranged(shipped: &[&'static str], kept: Option<&Buttons>, with_hidden: bool) -> Vec<(&'static str, bool)> {
    let Some(kept) = kept else { return shipped.iter().map(|id| (*id, false)).collect() };
    let mut order: Vec<&'static str> = kept.order.iter().filter_map(|id| shipped.iter().find(|one| **one == id.as_str()).copied()).collect();
    let rest: Vec<&'static str> = shipped.iter().copied().filter(|id| !order.contains(id)).collect();
    order.extend(rest);
    order.into_iter().map(|id| (id, kept.hidden.iter().any(|one| one == id))).filter(|(_, hidden)| with_hidden || !hidden).collect()
}

impl Buttons {
    /// Put `moved` just before `before`, given the order the module draws now.
    pub fn reorder(&mut self, drawn: &[&'static str], moved: &str, before: &str) {
        let mut order: Vec<String> = drawn.iter().filter(|id| **id != moved).map(|id| id.to_string()).collect();
        let at = order.iter().position(|id| id == before).unwrap_or(order.len());
        order.insert(at, moved.to_string());
        self.order = order;
    }

    pub fn toggle_hidden(&mut self, id: &str) {
        if let Some(at) = self.hidden.iter().position(|one| one == id) {
            self.hidden.remove(at);
        } else {
            self.hidden.push(id.to_string());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_layouts_read_and_each_holds_every_module_once() {
        let layouts = Layouts::shipped();
        assert_eq!(layouts.layouts.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Default", "Wide"]);
        for layout in &layouts.layouts {
            let mut found = modules(&layout.dock);
            found.sort();
            assert_eq!(found, ["bar", "rail", "ready", "themes", "voyage"], "{}", layout.name);
        }
    }

    #[test]
    fn a_layout_written_reads_back_the_same() {
        let layouts = Layouts::shipped();
        let text = serde_json::to_string_pretty(&layouts).expect("the layouts are written");
        let read: Layouts = ipc::decode("layouts", text.as_bytes()).expect("the layouts read back");
        assert_eq!(read, layouts);
    }

    #[test]
    fn a_hand_edit_that_breaks_the_tree_is_refused_with_its_line() {
        let broken = SHIPPED.replacen("180.0,\n          140.0", "180.0", 1);
        assert_ne!(broken, SHIPPED);
        let why = ipc::decode::<Layouts>("layouts", broken.as_bytes()).expect_err("a split short of a size is refused").to_string();
        assert!(why.contains("one size for each place") && why.contains("line"), "{why}");
    }

    #[test]
    fn the_next_layout_goes_round() {
        let mut layouts = Layouts::shipped();
        layouts.next();
        assert_eq!(layouts.current().name, "Wide");
        layouts.next();
        assert_eq!(layouts.current().name, "Default");
    }

    #[test]
    fn buttons_reorder_and_hide_by_id() {
        let shipped = ["one", "two", "three"];
        let mut kept = Buttons::default();
        kept.reorder(&shipped, "three", "one");
        kept.toggle_hidden("two");
        assert_eq!(arranged(&shipped, Some(&kept), false), [("three", false), ("one", false)]);
        assert_eq!(arranged(&shipped, Some(&kept), true), [("three", false), ("one", false), ("two", true)]);
    }
}
