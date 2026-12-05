//! The one layout a Job's Artifacts, Pull requests and Issues tabs, and its Retro, share, as the owner picked it on 4 Dec 2026: a Find
//! box and a sort menu, filter chips with one always on, groups by the tab's own states with no count, and one-line rows
//! whose time stands in one column. Each tab says what its rows are (`Item`) and what a press on one does; this draws them.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use chrono::{DateTime, Local};
use gpui::{canvas, div, prelude::*, AnyElement, Context, Entity, FontFeatures, FontWeight, Role, SharedString, Subscription, Window};
use gpui_component::input::{Escape, Input, InputEvent, InputState};

use super::rows::{glyph, tip, Size};
use super::side::Zone;
use super::JobView;
use crate::dropdown::Entry;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// Which list this is: a side pane's three tabs, or the retro's items beside the thread.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(super) enum Tab {
    Artifacts,
    Pulls,
    Issues,
    Retro,
}

impl Tab {
    pub(super) fn of(zone: Zone) -> Option<Tab> {
        match zone {
            Zone::Artifacts => Some(Tab::Artifacts),
            Zone::Pulls => Some(Tab::Pulls),
            Zone::Issues => Some(Tab::Issues),
            _ => None,
        }
    }

    pub(super) fn id(self) -> &'static str {
        match self {
            Tab::Artifacts => "artifacts",
            Tab::Pulls => "pulls",
            Tab::Issues => "issues",
            Tab::Retro => "retro",
        }
    }

    /// The list's name, as VoiceOver reads it.
    fn name(self) -> &'static str {
        match self {
            Tab::Artifacts => "Artifacts",
            Tab::Pulls => "Pull requests",
            Tab::Issues => "Issues",
            Tab::Retro => "Retro",
        }
    }

    /// What the menu that orders the rows is called: the retro groups its items by kind, the others sort.
    fn sort_name(self) -> &'static str {
        match self {
            Tab::Retro => "Group",
            _ => "Sort",
        }
    }

    /// The filter chips, All first. A row names the one other chip that lets it through (`Item::chip`).
    pub(super) fn chips(self) -> &'static [&'static str] {
        match self {
            Tab::Artifacts => &["All", "Pages", "Sketches", "Drafts"],
            Tab::Pulls => &["All", "Mine", "Others"],
            Tab::Issues => &["All", "P1", "P2", "P3"],
            Tab::Retro => &["All", "Back again", "You", "Future Jobs", "First mate"],
        }
    }

    /// The groups, in the order they are drawn.
    pub(super) fn groups(self) -> &'static [&'static str] {
        match self {
            Tab::Artifacts => &["Asks you", "Reading", "Approved", "Archived", "Claude", "External", "Links"],
            Tab::Pulls => &["Needs you", "Open", "Merged", "Closed"],
            Tab::Issues => &["Yours", "Open", "Closed"],
            Tab::Retro => &["Back again", "You", "Future Jobs", "First mate"],
        }
    }

    /// A group folded until he opens it: Closed pull requests, and the archived artifacts as before.
    pub(super) fn folded_at_first(self, group: usize) -> bool {
        matches!((self, group), (Tab::Pulls, 3) | (Tab::Artifacts, 3))
    }

    /// The hue a group's heading is set in: the hue of the state it gathers.
    pub(super) fn group_hue(self, group: usize) -> Token {
        match (self, group) {
            (Tab::Retro, 0) => token::STATUS_COMPLETED_FAILED,
            (Tab::Retro, 1) => token::STATUS_AWAITING_REVIEW,
            (Tab::Retro, 2) => token::ACCENT,
            (Tab::Retro, _) => token::FG_MUTED,
            (_, 0) => token::STATUS_AWAITING_REVIEW,
            (Tab::Artifacts, 2) => token::STATUS_COMPLETED_SUCCESS,
            (Tab::Artifacts, 4) => token::STATUS_HANDED_IN,
            (Tab::Artifacts, 5) => token::TOOL_LOOK,
            (Tab::Artifacts, 6) => token::ACCENT,
            (Tab::Pulls, 1) => token::STATUS_RUNNING,
            (Tab::Pulls, 2) => token::ACCENT,
            (Tab::Issues, 1) => token::FG_MUTED,
            (Tab::Artifacts, 1) => token::FG_MUTED,
            _ => token::FG_SUBTLE,
        }
    }
}

/// How the rows are ordered.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Sort {
    /// Under their groups, each group in the tab's own order.
    #[default]
    State,
    /// One list, newest first.
    Recent,
    /// One list, by title.
    AtoZ,
}

impl Sort {
    /// The orders a tab offers: the retro's items carry no time, so it has no Recent.
    fn all(tab: Tab) -> &'static [Sort] {
        match tab {
            Tab::Retro => &[Sort::State, Sort::AtoZ],
            _ => &[Sort::State, Sort::Recent, Sort::AtoZ],
        }
    }

    fn word(self, tab: Tab) -> &'static str {
        match (self, tab) {
            (Sort::State, Tab::Retro) => "Group: kind",
            (Sort::State, _) => "Group: state",
            (Sort::Recent, _) => "Recent",
            (Sort::AtoZ, _) => "A to Z",
        }
    }

    fn menu_id(self) -> &'static str {
        match self {
            Sort::State => "sort-state",
            Sort::Recent => "sort-recent",
            Sort::AtoZ => "sort-a-to-z",
        }
    }
}

/// Where the keys are in a list: its rows and headings, its chips, or its sort menu.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub(super) enum Part {
    #[default]
    Rows,
    Chips,
    Sort,
}

/// A row's mark, drawn only where it applies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Mark {
    Asks,
    Approved,
    Draft,
    Priority(u8),
}

/// A row's glyph: what it is and where it stands, in that state's hue, with the state named in its tooltip.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Glyph {
    pub icon: &'static str,
    pub hue: Token,
    /// A muted glyph on a sunken fill, for what is over: a closed issue or pull request.
    pub sunken: bool,
    pub said: String,
}

/// A row's card as the pane holds it now, read as the card opens.
pub(super) type Live = std::rc::Rc<dyn Fn(&gpui::App) -> Option<super::side_card::Card>>;

/// One row as the list draws it.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Item {
    pub key: String,
    /// Its group, by place in `Tab::groups`.
    pub group: usize,
    /// The chip besides All that lets it through, by place in `Tab::chips`; 0 for All alone.
    pub chip: usize,
    pub title: String,
    /// What Find reads besides the title, already held: a description, a body, a branch. Its first part is the tooltip.
    pub text: String,
    pub tooltip: Option<String>,
    /// What a rest of the pointer on the row opens, for the kinds that have one: a pull request and an issue.
    pub card: Option<super::side_card::Card>,
    pub at: Option<ipc::Instant>,
    pub glyph: Glyph,
    /// The number or id, where it has one.
    pub number: Option<String>,
    pub mark: Option<Mark>,
    /// The row's name as VoiceOver reads it, and as a walk or a test finds it.
    pub name: String,
}

/// One line of the list: a group's heading, or a row by its place among the items.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Line {
    Head { group: usize, folded: bool },
    Row(usize),
}

/// What a list keeps for a Job, while the app runs.
#[derive(Default)]
pub(super) struct Held {
    pub chip: usize,
    pub sort: Sort,
    pub part: Part,
    pub cursor: Option<String>,
    /// Groups folded or opened against how they start.
    pub flipped: HashSet<usize>,
}

impl Held {
    fn folded(&self, tab: Tab, group: usize) -> bool {
        tab.folded_at_first(group) != self.flipped.contains(&group)
    }
}

struct FindBox {
    job: SharedString,
    field: Entity<InputState>,
    _typed: Subscription,
}

/// Every list's keeping, by Job and tab, and the shown Job's Find boxes.
#[derive(Default)]
pub(super) struct Lists {
    held: HashMap<(String, Tab), Held>,
    finds: HashMap<Tab, FindBox>,
}

/// The key a Find box keeps its words under.
pub(super) fn kept_key(job: &str, tab: Tab) -> String {
    format!("side-list:{}:{job}", tab.id())
}

/// The key of a group's heading among the rows' keys, which the cursor moves over too.
fn head_key(group: usize) -> String {
    format!("\u{0}group:{group}")
}

fn head_of(key: &str) -> Option<usize> {
    key.strip_prefix("\u{0}group:")?.parse().ok()
}

/// Whether `query` is in the row's title or text, whatever the case. Nothing typed finds every row.
pub(super) fn found(item: &Item, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty() || item.title.to_lowercase().contains(&query) || item.text.to_lowercase().contains(&query)
}

/// The lines drawn: the rows the chip and Find let through, under their groups' headings where the sort is by state, a
/// group with none left out and a folded one with its heading alone; else one list with no headings.
pub(super) fn arranged(tab: Tab, items: &[Item], chip: usize, query: &str, sort: Sort, held: &Held) -> Vec<Line> {
    let mut shown: Vec<usize> = (0..items.len()).filter(|at| (chip == 0 || items[*at].chip == chip) && found(&items[*at], query)).collect();
    match sort {
        Sort::State => {
            let mut lines = Vec::new();
            for group in 0..tab.groups().len() {
                let rows: Vec<usize> = shown.iter().copied().filter(|at| items[*at].group == group).collect();
                if rows.is_empty() {
                    continue;
                }
                let folded = held.folded(tab, group);
                lines.push(Line::Head { group, folded });
                if !folded {
                    lines.extend(rows.into_iter().map(Line::Row));
                }
            }
            lines
        }
        Sort::Recent => {
            // Stable, so rows of the same moment keep the tab's order; one with no time goes last.
            shown.sort_by(|a, b| items[*b].at.cmp(&items[*a].at));
            shown.into_iter().map(Line::Row).collect()
        }
        Sort::AtoZ => {
            shown.sort_by_key(|at| items[*at].title.to_lowercase());
            shown.into_iter().map(Line::Row).collect()
        }
    }
}

/// The mark a row shows: no Asks you chip under the Asks you or Needs you heading, which says it already, and the
/// chip back in Recent and A to Z, where there is no heading.
pub(super) fn mark_shown(item: &Item, sort: Sort) -> Option<Mark> {
    match (sort, item.group, item.mark) {
        (Sort::State, 0, Some(Mark::Asks)) => None,
        (_, _, mark) => mark,
    }
}

/// The keys the cursor stops on, in the order drawn: headings and rows.
pub(super) fn stops(lines: &[Line], items: &[Item]) -> Vec<String> {
    lines
        .iter()
        .map(|line| match line {
            Line::Head { group, .. } => head_key(*group),
            Line::Row(at) => items[*at].key.clone(),
        })
        .collect()
}

/// A time as the list's column says it: `now`, `8m`, `2h` today, `Yesterday`, then a short date.
pub(super) fn relative(at: &str, now: DateTime<Local>) -> Option<String> {
    let then = DateTime::parse_from_rfc3339(at).ok()?.with_timezone(&Local);
    let minutes = (now - then).num_minutes();
    let days = (now.date_naive() - then.date_naive()).num_days();
    Some(match (minutes, days) {
        (..=0, _) => "now".to_string(),
        (1..=59, _) => format!("{minutes}m"),
        (_, ..=0) => format!("{}h", minutes / 60),
        (_, 1) => "Yesterday".to_string(),
        _ if then.format("%Y").to_string() == now.format("%Y").to_string() => then.format("%-d %b").to_string(),
        _ => then.format("%-d %b %Y").to_string(),
    })
}

/// The cursor's next (`1`) or previous (`-1`) stop; the first where it is on none.
pub(super) fn step(stops: &[String], on: Option<&str>, by: i32) -> Option<String> {
    let at = on.and_then(|on| stops.iter().position(|one| one == on));
    let next = match (at, by) {
        (None, _) => 0,
        (Some(at), by) if by > 0 => (at + 1).min(stops.len().saturating_sub(1)),
        (Some(at), _) => at.saturating_sub(1),
    };
    stops.get(next).cloned()
}

impl JobView {
    pub(super) fn list_held(&self, job: &str, tab: Tab) -> Option<&Held> {
        self.lists.held.get(&(job.to_string(), tab))
    }

    fn list_held_mut(&mut self, job: &str, tab: Tab) -> &mut Held {
        self.lists.held.entry((job.to_string(), tab)).or_default()
    }

    /// What the list's Find holds for the Job.
    pub(super) fn list_query(&self, job: &str, tab: Tab, cx: &gpui::App) -> String {
        crate::drafts::kept(&kept_key(job, tab), cx).unwrap_or_default()
    }

    /// The list's Find box for the Job on screen, made where the tab shows and holding the words it keeps.
    pub(super) fn keep_list_find(&mut self, id: &SharedString, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if self.lists.finds.get(&tab).is_some_and(|find| find.job == *id) {
            return;
        }
        let key = kept_key(id, tab);
        let field = cx.new(|cx| InputState::new(window, cx).placeholder("Find"));
        if let Some(words) = crate::drafts::kept(&key, cx) {
            field.update(cx, |field, cx| field.set_value(words, window, cx));
        }
        let typed = cx.subscribe_in(&field, window, move |_, field, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change) {
                crate::drafts::keep(&key, field.read(cx).value().as_ref(), cx);
                cx.notify();
            }
        });
        self.lists.finds.insert(tab, FindBox { job: id.clone(), field, _typed: typed });
    }

    /// ⌘F: the caret in the list's Find box.
    fn list_find(&mut self, job: &str, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let id = SharedString::from(job.to_string());
        self.keep_list_find(&id, tab, window, cx);
        if let Some(find) = self.lists.finds.get(&tab) {
            find.field.update(cx, |field, cx| field.focus(window, cx));
        }
        cx.notify();
    }

    /// Esc in the Find box: its words cleared, and the keys back on the rows.
    fn list_find_cleared(&mut self, job: &str, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(find) = self.lists.finds.get(&tab).filter(|find| find.job.as_ref() == job) {
            find.field.update(cx, |field, cx| field.set_value("", window, cx));
        }
        crate::drafts::keep(&kept_key(job, tab), "", cx);
        if let Some(page) = self.pages.get(job) {
            window.focus(&page.keys.spot(&format!("side-list:{}", tab.id()), cx).focus, cx);
        }
        cx.notify();
    }

    /// Whether an Esc belongs to the list before it belongs to the pane around it: the Find box holds the keys, or they
    /// are on the chips or the sort menu.
    pub(super) fn list_holds_escape(&self, job: &str, tab: Tab, window: &Window, cx: &gpui::App) -> bool {
        use gpui::Focusable;
        let in_find = self.lists.finds.get(&tab).filter(|find| find.job.as_ref() == job).is_some_and(|find| find.field.read(cx).focus_handle(cx).is_focused(window));
        in_find || self.list_held(job, tab).is_some_and(|held| held.part != Part::Rows)
    }

    /// A group's heading pressed: folded, or opened again.
    pub(super) fn list_fold(&mut self, job: &str, tab: Tab, group: usize, cx: &mut Context<Self>) {
        let held = self.list_held_mut(job, tab);
        if !held.flipped.remove(&group) {
            held.flipped.insert(group);
        }
        cx.notify();
    }

    fn list_chip(&mut self, job: &str, tab: Tab, chip: usize, cx: &mut Context<Self>) {
        let held = self.list_held_mut(job, tab);
        if held.chip != chip {
            held.chip = chip;
            crate::ui_sounds::moved();
        }
        cx.notify();
    }

    fn list_sort(&mut self, job: &str, tab: Tab, sort: Sort, cx: &mut Context<Self>) {
        self.list_held_mut(job, tab).sort = sort;
        cx.notify();
    }

    fn open_list_sort(&mut self, job: &str, tab: Tab, at: gpui::Point<gpui::Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.list_held(job, tab).map(|held| held.sort).unwrap_or_default();
        let entries = Sort::all(tab).iter().map(|one| Entry::Choice { id: one.menu_id(), label: one.word(tab).into(), on: *one == now }).collect();
        let back = self.pages.get(job).map(|page| page.keys.spot(&format!("side-list:{}", tab.id()), cx).focus);
        let job = job.to_string();
        self.open_button_menu(tab.sort_name(), entries, at, back, move |this, picked, _, cx| {
            if let Some(one) = Sort::all(tab).iter().copied().find(|one| one.menu_id() == picked) {
                this.list_sort(&job, tab, one, cx);
            }
        }, window, cx);
    }

    /// A row pressed: the keys come to its list, on that row.
    pub(super) fn list_pressed(&mut self, job: &str, tab: Tab, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(page) = self.pages.get(job) {
            window.focus(&page.keys.spot(&format!("side-list:{}", tab.id()), cx).focus, cx);
        }
        let held = self.list_held_mut(job, tab);
        held.part = Part::Rows;
        held.cursor = Some(key.to_string());
        cx.notify();
    }

    /// A row's key opened, as a press on it opens it.
    fn list_open(&mut self, job: &str, tab: Tab, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        match tab {
            Tab::Artifacts => self.open_artifact_row(job, key, window, cx),
            Tab::Pulls => self.open_pull_row(job, key, window, cx),
            Tab::Issues => self.open_issue_row(job, key, window, cx),
            Tab::Retro => self.open_retro_row(job, key, cx),
        }
    }

    /// The keys of a list: ⌘F to Find; ↓ ↑ (and J K) along the headings and rows, Enter to open a row or fold a heading,
    /// Space to fold one; Tab and ⇧Tab between the rows, the chips and the sort menu, ← → along the chips or the sorts.
    #[allow(clippy::too_many_arguments)]
    fn list_act(&mut self, job: &str, tab: Tab, stops: &[String], act: &crate::keymap::Act, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.list_held(job, tab);
        let part = held.map(|held| held.part).unwrap_or_default();
        let on = held.and_then(|held| held.cursor.clone());
        match (act.id, part) {
            ("list_find", _) => self.list_find(job, tab, window, cx),
            ("features_move", _) => {
                let to = step(stops, on.as_deref(), if act.slot % 2 == 0 { 1 } else { -1 });
                if to.is_some() && to != on {
                    crate::ui_sounds::moved();
                }
                let held = self.list_held_mut(job, tab);
                held.part = Part::Rows;
                if to.is_some() {
                    held.cursor = to;
                }
                cx.notify();
            }
            ("features_open", Part::Rows) | ("list_fold", Part::Rows) => {
                let Some(on) = on.filter(|on| stops.contains(on)) else { return };
                match head_of(&on) {
                    Some(group) => self.list_fold(job, tab, group, cx),
                    None if act.id == "features_open" => self.list_open(job, tab, &on, window, cx),
                    None => cx.propagate(),
                }
            }
            ("features_open", Part::Chips) | ("list_fold", Part::Chips) => {
                self.list_held_mut(job, tab).part = Part::Rows;
                cx.notify();
            }
            ("features_open", Part::Sort) | ("list_fold", Part::Sort) => {
                let at = self.pages.get(job).map(|page| crate::dropdown::under(page.keys.spot(&format!("side-sort:{}", tab.id()), cx).bounds.get()));
                self.open_list_sort(job, tab, at.unwrap_or_else(|| window.mouse_position()), window, cx);
            }
            ("features_chip", Part::Chips) => {
                let chips = tab.chips().len() as isize;
                let now = held.map_or(0, |held| held.chip) as isize;
                let next = (now + if act.slot == 0 { -1 } else { 1 }).clamp(0, chips - 1) as usize;
                self.list_chip(job, tab, next, cx);
            }
            ("features_chip", Part::Sort) => {
                let now = held.map(|held| held.sort).unwrap_or_default();
                let all = Sort::all(tab);
                let at = all.iter().position(|one| *one == now).unwrap_or(0) as isize;
                let next = all[(at + if act.slot == 0 { -1 } else { 1 }).clamp(0, all.len() as isize - 1) as usize];
                self.list_sort(job, tab, next, cx);
            }
            ("features_pane", _) => {
                let order = [Part::Rows, Part::Chips, Part::Sort];
                let at = order.iter().position(|one| *one == part).unwrap_or(0);
                let next = order[if act.slot == 0 { (at + 1) % 3 } else { (at + 2) % 3 }];
                self.list_held_mut(job, tab).part = next;
                cx.notify();
            }
            _ => cx.propagate(),
        }
    }

    /// A list of the shared layout: the bar, the chips, then the groups and rows. `draw` draws a row with the presses
    /// its tab gives it, `on` where the cursor stands on it.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn side_list(&self, id: &SharedString, tab: Tab, items: &[Item], draw: &dyn Fn(&Item, bool) -> AnyElement, look: &Look, window: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let page = self.pages.get(id)?;
        let empty = Held::default();
        let held = self.list_held(id, tab).unwrap_or(&empty);
        let query = self.list_query(id, tab, cx);
        let lines = arranged(tab, items, held.chip, &query, held.sort, held);
        let keyed = stops(&lines, items);
        let spot = page.keys.spot(&format!("side-list:{}", tab.id()), cx);
        let focused = spot.focus.is_focused(window);
        let cursor = held.cursor.clone();

        let bar = self.list_bar(id, tab, held, focused, look, cx);
        let chips = tab
            .chips()
            .iter()
            .enumerate()
            .map(|(at, &word)| {
                let (job, focus) = (id.to_string(), spot.focus.clone());
                let picked = at == held.chip;
                let chip = super::story::view::filter_tab(look, SharedString::from(format!("{}-chip-{word}", tab.id())), word, picked, picked && focused && held.part == Part::Chips).on_click(cx.listener(
                    move |this, _, window, cx| {
                        window.focus(&focus, cx);
                        this.list_held_mut(&job, tab).part = Part::Chips;
                        this.list_chip(&job, tab, at, cx);
                    },
                ));
                labelled(chip.aria_selected(picked), Role::Tab, word).into_any_element()
            })
            .collect();
        let chips = super::story::view::filter_row(look, chips_name(tab), chips_name(tab), look.length(token::SPACE_1), chips);
        let drawn: Vec<AnyElement> = lines
            .iter()
            .map(|line| match line {
                Line::Head { group, folded } => self.list_head(id, tab, *group, *folded, cursor.as_deref() == Some(head_key(*group).as_str()), &spot.focus, look, cx),
                Line::Row(at) => {
                    let on = cursor.as_deref() == Some(items[*at].key.as_str());
                    match mark_shown(&items[*at], held.sort) {
                        shown if shown == items[*at].mark => draw(&items[*at], on),
                        shown => draw(&Item { mark: shown, ..items[*at].clone() }, on),
                    }
                }
            })
            .collect();
        let (job, acted) = (id.to_string(), id.to_string());
        let rows = labelled(div().id(SharedString::from(format!("{}-rows", tab.id()))).flex().flex_col().children(drawn), Role::List, tab.name());
        let root = div()
            .id(SharedString::from(format!("pane-{}", tab.id())))
            .key_context(crate::generated::actions::ActionScope::Features.key_context().unwrap_or_default())
            .track_focus(&spot.focus)
            .flex()
            .flex_col()
            .on_action(cx.listener(move |this, act: &crate::keymap::Act, window, cx| this.list_act(&acted, tab, &keyed, act, window, cx)))
            .on_key_down(cx.listener(move |this, event: &gpui::KeyDownEvent, window, cx| {
                let modifiers = event.keystroke.modifiers;
                let held = this.list_held_mut(&job, tab);
                match (event.keystroke.key.as_str(), modifiers.shift, modifiers.modified()) {
                    // Escape gives the keys back to the rows from the chips or the sort menu, as on the Story tab.
                    ("escape", false, false) if held.part != Part::Rows => {
                        held.part = Part::Rows;
                        cx.notify();
                    }
                    // ⇧R on an archived artifact lifts the archive, as it did before the lists shared a layout.
                    ("r", true, true) if tab == Tab::Artifacts => {
                        let Some(on) = held.cursor.clone() else { return };
                        this.restore_artifact_row(&job, &on, window, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .child(bar)
            .child(chips)
            .child(rows);
        Some(labelled(root, Role::Group, tab.name()).into_any_element())
    }

    /// The bar over a list: its Find box, then the sort menu.
    fn list_bar(&self, id: &SharedString, tab: Tab, held: &Held, focused: bool, look: &Look, cx: &Context<Self>) -> AnyElement {
        let find = self.lists.finds.get(&tab).filter(|find| find.job == *id).map(|find| {
            let job = id.to_string();
            labelled(
                div()
                    .id(SharedString::from(format!("{}-find", tab.id())))
                    .key_context(crate::keymap::TEXT_BOX)
                    .flex_1()
                    .min_w_0()
                    .capture_action(cx.listener(move |this, _: &Escape, window, cx| {
                        this.list_find_cleared(&job, tab, window, cx);
                        cx.stop_propagation();
                    }))
                    .child(
                        Input::new(&find.field)
                            .h(look.length(token::H_CONTROL))
                            .rounded(look.length(token::RADIUS_MD))
                            .prefix(gpui::svg().path(crate::assets::icon_path("search")).size(look.length(token::SPACE_3)).text_color(look.color(token::FG_SUBTLE))),
                    ),
                Role::SearchInput,
                format!("Find in {}", tab.name()),
            )
            .into_any_element()
        });
        // The Find box is made where the tab shows; a frame drawn before that keeps its room.
        let find = find.unwrap_or_else(|| div().flex_1().h(look.length(token::H_CONTROL)).into_any_element());
        let sort = held.sort;
        let ringed = focused && held.part == Part::Sort;
        let edges = self.pages.get(id).map(|page| page.keys.spot(&format!("side-sort:{}", tab.id()), cx).bounds);
        let job = id.to_string();
        let button = div()
            .id(SharedString::from(format!("{}-sort", tab.id())))
            .relative()
            .flex_none()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .h(look.length(token::H_CONTROL))
            .px(look.length(token::SPACE_2))
            .rounded(look.length(token::RADIUS_MD))
            .border(look.length(token::BORDER_WIDTH))
            .border_color(look.color(if ringed { token::ACCENT } else { token::BORDER_DEFAULT }))
            .bg(look.color(token::BG_SUNKEN))
            .text_size(look.length(token::TEXT_XS))
            .text_color(look.color(token::FG_MUTED))
            .cursor_pointer()
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .tooltip(tip(tab.sort_name()))
            .child(glyph(look, "arrow-up-down", Size::Small, look.color(token::FG_SUBTLE)))
            .child(sort.word(tab))
            .child(glyph(look, "chevron-down", Size::Small, look.color(token::FG_SUBTLE)))
            .children(edges.map(|edges| canvas(move |bounds, _, _| edges.set(bounds), |_, _, _, _| {}).absolute().top_0().left_0().size_full()))
            .on_click(cx.listener(move |this, event: &gpui::ClickEvent, window, cx| {
                this.list_held_mut(&job, tab).part = Part::Sort;
                this.open_list_sort(&job, tab, event.position(), window, cx);
            }));
        let sort = labelled(button, Role::ComboBox, tab.sort_name());
        div().flex().items_center().gap(look.length(token::SPACE_2)).pt(look.length(token::SPACE_1)).child(find).child(sort).into_any_element()
    }

    /// A group's heading: its chevron and its word in small capitals, with no count. A press, Enter or Space folds it.
    #[allow(clippy::too_many_arguments)]
    fn list_head(&self, id: &SharedString, tab: Tab, group: usize, folded: bool, on: bool, focus: &gpui::FocusHandle, look: &Look, cx: &Context<Self>) -> AnyElement {
        let word = tab.groups()[group];
        let hue = look.color(tab.group_hue(group));
        let (job, focus) = (id.to_string(), focus.clone());
        let head = div()
            .id(SharedString::from(format!("{}-group-{group}", tab.id())))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_1))
            .px(look.length(token::SPACE_1))
            .pt(look.length(token::SPACE_3))
            .pb(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_SM))
            .text_size(look.length(token::TEXT_2XS))
            .line_height(look.length(token::LEADING_2XS))
            .font_weight(FontWeight(look.number(token::WEIGHT_HEADING)))
            .text_color(hue)
            .cursor_pointer()
            .when(on, |head| head.bg(look.color(token::BG_HOVER)))
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .child(glyph(look, if folded { "chevron-right" } else { "chevron-down" }, Size::Small, look.color(token::FG_SUBTLE)))
            .child(SharedString::from(word.to_uppercase()))
            .on_click(cx.listener(move |this, _, window, cx| {
                window.focus(&focus, cx);
                let held = this.list_held_mut(&job, tab);
                held.part = Part::Rows;
                held.cursor = Some(head_key(group));
                this.list_fold(&job, tab, group, cx);
            }));
        labelled(head.aria_expanded(!folded), Role::Button, word).into_any_element()
    }

    /// The row every list draws: the glyph in its tinted square, the number, the title, a mark where one applies, and the
    /// time in a column of one width down the list. `trail` stands after the time, at one width too where a tab has it.
    /// `live` reads the row's card again as it opens, for what the pane learns after the pointer is on the row.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn side_row(&self, tab: Tab, item: &Item, on: bool, trail: Option<AnyElement>, live: Option<Live>, now: DateTime<Local>, look: &Look) -> gpui::Stateful<gpui::Div> {
        let key = &item.key;
        let tile_side = look.length(token::SPACE_6) + look.length(token::BORDER_WIDTH) * 2.;
        let hue = look.color(item.glyph.hue);
        let (ink, fill) = if item.glyph.sunken { (look.color(token::FG_SUBTLE), look.color(token::BG_SUNKEN)) } else { (hue, hue.opacity(0.18)) };
        // A row with a card says all of it there: a tooltip of its own inside would open over the card.
        let carded = item.card.is_some();
        let tile = labelled(
            div()
                .id(SharedString::from(format!("{}-glyph:{key}", tab.id())))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .size(tile_side)
                .rounded(look.length(token::RADIUS_MD))
                .bg(fill)
                .when(!carded, |tile| tile.tooltip(tip(item.glyph.said.clone())))
                .child(glyph(look, item.glyph.icon, Size::Large, ink)),
            Role::Image,
            item.glyph.said.clone(),
        );
        let figures = FontFeatures(Arc::new(vec![("tnum".to_string(), 1)]));
        let number = item.number.clone().map(|number| div().flex_none().text_color(look.color(token::FG_SUBTLE)).font_features(figures.clone()).child(SharedString::from(number)));
        let title = div()
            .id(SharedString::from(format!("{}-title:{key}", tab.id())))
            .flex_1()
            // A floor, so a narrow pane narrows the time column before the title is gone.
            .min_w(look.length(token::SPACE_8))
            .truncate()
            .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
            .text_color(look.color(token::FG_DEFAULT))
            .when_some(item.tooltip.clone().filter(|said| !said.trim().is_empty() && !carded), |title, said| title.tooltip(tip(said)))
            .child(SharedString::from(item.title.clone()));
        let mark = item.mark.map(|mark| self.list_mark(tab, key, mark, carded, look));
        let said = item.at.as_ref().and_then(|at| relative(at.as_str(), now));
        let full = item.at.as_ref().and_then(|at| crate::settings::time::stamp_at(at.as_str()));
        let time = div()
            .id(SharedString::from(format!("{}-time:{key}", tab.id())))
            .w(look.length(token::H_CONTROL) * 2.)
            .min_w_0()
            .truncate()
            .text_right()
            .text_size(look.length(token::TEXT_2XS))
            .text_color(look.color(token::FG_SUBTLE))
            .font_features(figures)
            .when_some(full.filter(|_| !carded), |time, full| time.tooltip(tip(full)))
            .children(said.map(SharedString::from));
        // What the card covers: all of the row but its acts, whose own tooltips stand alone.
        let wait = look.duration(token::TOOLTIP_DELAY);
        let lead = div()
            .id(SharedString::from(format!("{}-card:{key}", tab.id())))
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .child(tile)
            .children(number)
            .child(title)
            .children(mark)
            // The retro's items carry no time; its state stands after the row instead.
            .children((tab != Tab::Retro).then_some(time))
            .when_some(item.card.clone(), |lead, card| lead.tooltip_show_delay(wait).hoverable_tooltip(card.tip(live)));
        div()
            .id(SharedString::from(format!("{}-row:{key}", tab.id())))
            .flex()
            .items_center()
            .gap(look.length(token::SPACE_2))
            .h(tile_side + look.length(token::SPACE_3))
            .px(look.length(token::SPACE_1))
            .rounded(look.length(token::RADIUS_MD))
            .text_size(look.length(token::TEXT_XS))
            .line_height(look.length(token::LEADING_XS))
            .cursor_pointer()
            .when(on, |row| row.bg(look.color(token::BG_HOVER)))
            .hover(|style| style.bg(look.color(token::BG_HOVER)))
            .child(lead)
            .children(trail)
    }

    /// A row's mark: Asks you in the awaiting-review hue, an approved tick, a Draft tag, or the priority.
    fn list_mark(&self, tab: Tab, key: &str, mark: Mark, carded: bool, look: &Look) -> AnyElement {
        let id = SharedString::from(format!("{}-mark:{key}", tab.id()));
        let chip = |hue: Token, word: String, said: &str| {
            let ink = look.color(hue);
            labelled(
                div()
                    .id(id.clone())
                    .flex_none()
                    .flex()
                    .items_center()
                    .h(look.length(token::H_BADGE))
                    .px(look.length(token::SPACE_2))
                    .rounded(look.length(token::RADIUS_SM))
                    .bg(ink.opacity(0.14))
                    .text_size(look.length(token::TEXT_2XS))
                    .font_weight(FontWeight(look.number(token::WEIGHT_MEDIUM)))
                    .text_color(ink)
                    .when(!carded, |chip| chip.tooltip(tip(said.to_string())))
                    .child(SharedString::from(word)),
                Role::Image,
                said.to_string(),
            )
            .into_any_element()
        };
        match mark {
            Mark::Asks => chip(token::STATUS_AWAITING_REVIEW, "Asks you".into(), "Asks you"),
            Mark::Draft => chip(token::STATUS_NOT_STARTED, "Draft".into(), "Draft"),
            Mark::Priority(level) => chip(priority_hue(level), format!("P{level}"), &format!("Priority {level}")),
            Mark::Approved => labelled(
                div().id(id).flex_none().flex().items_center().when(!carded, |mark| mark.tooltip(tip("Approved"))).child(glyph(look, "circle-check", Size::Large, look.color(token::STATUS_COMPLETED_SUCCESS))),
                Role::Image,
                "Approved",
            )
            .into_any_element(),
        }
    }
}

fn chips_name(tab: Tab) -> &'static str {
    match tab {
        Tab::Artifacts => "Artifacts filter",
        Tab::Pulls => "Pull requests filter",
        Tab::Issues => "Issues filter",
        Tab::Retro => "Retro filter",
    }
}

pub(super) fn priority_hue(level: u8) -> Token {
    match level {
        0 | 1 => token::STATUS_COMPLETED_FAILED,
        2 => token::STATUS_AWAITING_REVIEW,
        _ => token::STATUS_NOT_STARTED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(key: &str, group: usize, chip: usize, title: &str, text: &str, at: Option<&str>) -> Item {
        Item {
            key: key.into(),
            group,
            chip,
            title: title.into(),
            text: text.into(),
            tooltip: None,
            card: None,
            at: at.map(|at| ipc::Instant::carried(format!("2026-12-04T{at}:00Z"))),
            glyph: Glyph { icon: "ticket", hue: token::ACCENT, sunken: false, said: String::new() },
            number: None,
            mark: None,
            name: key.into(),
        }
    }

    fn rows(lines: &[Line], items: &[Item]) -> Vec<String> {
        stops(lines, items).into_iter().map(|key| key.replace("\u{0}group:", "#")).collect()
    }

    fn pulls() -> Vec<Item> {
        vec![
            item("b", 1, 1, "Open one", "", Some("10:00")),
            item("c", 3, 2, "Closed one", "", Some("11:00")),
            item("a", 0, 1, "Asks one", "", Some("09:00")),
            item("d", 2, 1, "merged one", "the chip reads the line", None),
        ]
    }

    #[test]
    fn rows_stand_under_their_groups_in_the_tabs_order_and_a_group_with_none_is_left_out() {
        let items = [item("x", 2, 0, "Done", "", None), item("y", 0, 0, "Asks", "", None)];
        let lines = arranged(Tab::Issues, &items, 0, "", Sort::State, &Held::default());
        assert_eq!(rows(&lines, &items), ["#0", "y", "#2", "x"], "Yours, then Closed; Open holds none and has no heading");
    }

    #[test]
    fn closed_pull_requests_start_folded_and_a_folded_group_keeps_its_heading_alone() {
        let items = pulls();
        let mut held = Held::default();
        let lines = arranged(Tab::Pulls, &items, 0, "", Sort::State, &held);
        assert_eq!(rows(&lines, &items), ["#0", "a", "#1", "b", "#2", "d", "#3"], "Closed is folded at first");
        assert!(lines.contains(&Line::Head { group: 3, folded: true }));
        held.flipped.insert(3);
        held.flipped.insert(0);
        let lines = arranged(Tab::Pulls, &items, 0, "", Sort::State, &held);
        assert_eq!(rows(&lines, &items), ["#0", "#1", "b", "#2", "d", "#3", "c"], "Closed opened, Needs you folded");
        assert!(!Tab::Issues.folded_at_first(2), "an issue's Closed starts open");
    }

    #[test]
    fn a_chip_lets_through_only_its_rows_and_all_lets_every_row_through() {
        let items = pulls();
        let lines = arranged(Tab::Pulls, &items, 2, "", Sort::Recent, &Held::default());
        assert_eq!(rows(&lines, &items), ["c"], "Others");
        let lines = arranged(Tab::Pulls, &items, 1, "", Sort::Recent, &Held::default());
        assert_eq!(rows(&lines, &items), ["b", "a", "d"], "Mine");
        assert_eq!(arranged(Tab::Pulls, &items, 0, "", Sort::Recent, &Held::default()).len(), 4);
        assert_eq!(Tab::Artifacts.chips(), ["All", "Pages", "Sketches", "Drafts"]);
        assert_eq!(Tab::Pulls.chips(), ["All", "Mine", "Others"]);
        assert_eq!(Tab::Issues.chips(), ["All", "P1", "P2", "P3"]);
    }

    #[test]
    fn find_reads_the_title_and_the_text_whatever_the_case() {
        let items = pulls();
        assert!(found(&items[0], "OPEN"), "the title");
        assert!(found(&items[3], "Chip Reads"), "the text");
        assert!(!found(&items[1], "chip"));
        assert!(found(&items[1], "  "), "nothing typed finds every row");
        let lines = arranged(Tab::Pulls, &items, 0, "one", Sort::AtoZ, &Held::default());
        assert_eq!(rows(&lines, &items).len(), 4);
        let lines = arranged(Tab::Pulls, &items, 0, "line", Sort::State, &Held::default());
        assert_eq!(rows(&lines, &items), ["#2", "d"], "only the group holding a row found is drawn");
    }

    #[test]
    fn recent_and_a_to_z_draw_one_list_with_no_headings() {
        let items = pulls();
        let held = Held { flipped: [0].into_iter().collect(), ..Held::default() };
        let recent = arranged(Tab::Pulls, &items, 0, "", Sort::Recent, &held);
        assert_eq!(rows(&recent, &items), ["c", "b", "a", "d"], "newest first, a row with no time last, folds ignored");
        let named = arranged(Tab::Pulls, &items, 0, "", Sort::AtoZ, &held);
        assert_eq!(rows(&named, &items), ["a", "c", "d", "b"], "by title, whatever the case");
        assert!(recent.iter().chain(&named).all(|line| matches!(line, Line::Row(_))));
    }

    #[test]
    fn the_asks_you_chip_stands_down_under_its_own_heading_and_returns_in_a_flat_list() {
        let asking = Item { mark: Some(Mark::Asks), ..item("a", 0, 0, "Asking", "", None) };
        let elsewhere = Item { mark: Some(Mark::Draft), ..item("b", 0, 0, "Draft", "", None) };
        assert_eq!(mark_shown(&asking, Sort::State), None, "the heading says it");
        assert_eq!(mark_shown(&asking, Sort::Recent), Some(Mark::Asks));
        assert_eq!(mark_shown(&asking, Sort::AtoZ), Some(Mark::Asks));
        assert_eq!(mark_shown(&elsewhere, Sort::State), Some(Mark::Draft), "every other mark stays");
    }

    #[test]
    fn the_time_reads_minutes_hours_yesterday_then_a_short_date() {
        let now = DateTime::parse_from_rfc3339("2026-12-04T15:00:00+00:00").unwrap().with_timezone(&Local);
        let ago = |minutes: i64| (now - chrono::Duration::minutes(minutes)).to_rfc3339();
        assert_eq!(relative(&ago(0), now).as_deref(), Some("now"));
        assert_eq!(relative(&ago(8), now).as_deref(), Some("8m"));
        let today = now.date_naive().and_hms_opt(0, 30, 0).unwrap().and_local_timezone(Local).unwrap();
        let hours = (now - today).num_hours();
        if hours >= 1 {
            assert_eq!(relative(&today.to_rfc3339(), now), Some(format!("{hours}h")), "earlier today");
        }
        let yesterday = (now.date_naive() - chrono::Days::new(1)).and_hms_opt(9, 0, 0).unwrap().and_local_timezone(Local).unwrap();
        assert_eq!(relative(&yesterday.to_rfc3339(), now).as_deref(), Some("Yesterday"));
        let before = (now.date_naive() - chrono::Days::new(5)).and_hms_opt(9, 0, 0).unwrap().and_local_timezone(Local).unwrap();
        assert_eq!(relative(&before.to_rfc3339(), now), Some(before.format("%-d %b").to_string()));
        assert_eq!(relative("2025-03-02T09:00:00Z", now).as_deref(), Some("2 Mar 2025"), "another year names it");
        assert_eq!(relative("not a time", now), None);
    }

    #[test]
    fn the_cursor_moves_over_headings_and_rows_and_stops_at_the_ends() {
        let ids: Vec<String> = ["a", "b", "c"].iter().map(|id| id.to_string()).collect();
        assert_eq!(step(&ids, None, 1).as_deref(), Some("a"), "the first where none is on");
        assert_eq!(step(&ids, Some("a"), 1).as_deref(), Some("b"));
        assert_eq!(step(&ids, Some("c"), 1).as_deref(), Some("c"));
        assert_eq!(step(&ids, Some("b"), -1).as_deref(), Some("a"));
        assert_eq!(step(&ids, Some("a"), -1).as_deref(), Some("a"));
        assert_eq!(step(&[], None, 1), None);
    }

    /// The side-lists Job open with its Pull requests tab in front, the registry's keys bound and the keys on the list.
    fn pulls_job(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "side-lists", "mock-01", gpui::size(gpui::px(2400.), gpui::px(1400.)), |_| {});
        cx.update(|_, cx| crate::keymap::install(&crate::keymap::Rebinding::default(), cx));
        view.update_in(cx, |view, window, cx| view.add_tab("pulls", window, cx));
        super::super::parts_fold::redraw(cx);
        view.update_in(cx, |view, window, cx| {
            let focus = view.pages.get("mock-01").expect("the Job's page").keys.spot("side-list:pulls", cx).focus;
            window.focus(&focus, cx);
        });
        super::super::parts_fold::redraw(cx);
        (view, cx)
    }

    fn held_of(view: &gpui::Entity<JobView>, cx: &mut gpui::VisualTestContext) -> (Option<String>, Part, usize, Sort, Vec<usize>) {
        view.read_with(cx, |view, _| {
            let held = view.list_held("mock-01", Tab::Pulls);
            let mut flipped: Vec<usize> = held.map(|held| held.flipped.iter().copied().collect()).unwrap_or_default();
            flipped.sort();
            (held.and_then(|held| held.cursor.clone()), held.map(|held| held.part).unwrap_or_default(), held.map_or(0, |held| held.chip), held.map(|held| held.sort).unwrap_or_default(), flipped)
        })
    }

    #[gpui::test]
    fn the_pull_requests_tab_draws_its_groups_and_no_state_tabs(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = pulls_job(cx);
        for group in ["Needs you", "Open", "Merged", "Closed"] {
            assert!(super::super::parts_fold::drawn(cx, Role::Button, group), "{group} is drawn");
        }
        assert!(super::super::parts_fold::drawn(cx, Role::Button, "Pull request #2210 Show the merge line in a Session"), "a description waits on him for #2210");
        assert!(!super::super::parts_fold::drawn(cx, Role::Button, "Pull request #2195 Colour the chip by the branch's age"), "Closed starts folded");
        assert!(!super::super::parts_fold::drawn(cx, Role::TabList, "Pull request state"), "the Open, Merged and Closed tabs are gone");
        assert!(super::super::parts_fold::drawn(cx, Role::TabList, "Pull requests filter"));
        assert!(super::super::parts_fold::drawn(cx, Role::ComboBox, "Sort"));
    }

    #[gpui::test]
    fn arrows_walk_the_headings_and_rows_and_space_or_enter_fold_a_heading(cx: &mut gpui::TestAppContext) {
        let (view, cx) = pulls_job(cx);
        cx.simulate_keystrokes("down");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).0, Some(head_key(0)), "the first stop is Needs you's heading");
        cx.simulate_keystrokes("space");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).4, [0], "Space folds it");
        assert!(!super::super::parts_fold::drawn(cx, Role::Button, "Pull request #2210 Show the merge line in a Session"));
        cx.simulate_keystrokes("enter");
        super::super::parts_fold::redraw(cx);
        assert!(held_of(&view, cx).4.is_empty(), "Enter opens it again");
        cx.simulate_keystrokes("down");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).0.as_deref(), Some("pr:2210"), "↓ moves onto its row");
        cx.simulate_keystrokes("up");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).0, Some(head_key(0)));
    }

    #[gpui::test]
    fn tab_reaches_the_chips_and_the_sort_menu_and_the_arrows_move_along_them(cx: &mut gpui::TestAppContext) {
        let (view, cx) = pulls_job(cx);
        cx.simulate_keystrokes("tab");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).1, Part::Chips);
        cx.simulate_keystrokes("right");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).2, 1, "→ puts Mine on");
        cx.simulate_keystrokes("tab");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).1, Part::Sort);
        cx.simulate_keystrokes("right");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).3, Sort::Recent, "→ on the sort menu moves to Recent");
        assert!(!super::super::parts_fold::drawn(cx, Role::Button, "Needs you"), "Recent draws no heading");
        cx.simulate_keystrokes("escape");
        super::super::parts_fold::redraw(cx);
        assert_eq!(held_of(&view, cx).1, Part::Rows, "Esc gives the keys back to the rows");
    }

    #[gpui::test]
    fn cmd_f_finds_in_the_list_keeps_the_words_and_esc_clears_them(cx: &mut gpui::TestAppContext) {
        let (view, cx) = pulls_job(cx);
        cx.simulate_keystrokes("cmd-f");
        super::super::parts_fold::redraw(cx);
        cx.simulate_input("clash");
        super::super::parts_fold::redraw(cx);
        assert_eq!(cx.update(|_, cx| crate::drafts::kept(&kept_key("mock-01", Tab::Pulls), cx)).as_deref(), Some("clash"), "the words are kept for the Job");
        assert!(super::super::parts_fold::drawn(cx, Role::Button, "Pull request #2213 Read write clashes from Fleet"), "#2213's description holds it");
        assert!(!super::super::parts_fold::drawn(cx, Role::Button, "Pull request #2209 Open pull requests in Armada"));
        cx.simulate_keystrokes("escape");
        super::super::parts_fold::redraw(cx);
        assert_eq!(cx.update(|_, cx| crate::drafts::kept(&kept_key("mock-01", Tab::Pulls), cx)), None, "Esc clears it");
        assert!(super::super::parts_fold::drawn(cx, Role::Button, "Pull request #2209 Open pull requests in Armada"));
        let _ = view;
    }

    /// The side-lists Job open with its Issues tab in front.
    fn issues_job(cx: &mut gpui::TestAppContext) -> (gpui::Entity<JobView>, &mut gpui::VisualTestContext) {
        let (view, cx) = super::super::parts_fold::rooted_job(cx, "side-lists", "mock-01", gpui::size(gpui::px(2400.), gpui::px(1400.)), |_| {});
        view.update_in(cx, |view, window, cx| view.add_tab("issues", window, cx));
        super::super::parts_fold::redraw(cx);
        (view, cx)
    }

    /// The pointer on the left of the row named `name` and left to rest past the card's wait.
    fn rest_on(cx: &mut gpui::VisualTestContext, name: &str) {
        let bounds = cx
            .update(|window, cx| cx.try_global::<crate::labels::LabelBook>().and_then(|book| book.find(window.window_handle().window_id(), Role::Button, name)).map(|one| one.bounds))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        cx.simulate_mouse_move(gpui::point(bounds.left() + bounds.size.width * 0.3, bounds.center().y), None::<gpui::MouseButton>, gpui::Modifiers::none());
        super::super::parts_fold::redraw(cx);
        cx.executor().advance_clock(std::time::Duration::from_millis(900));
        super::super::parts_fold::redraw(cx);
    }

    #[gpui::test]
    fn resting_on_a_pull_request_row_opens_its_card_with_its_facts(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = pulls_job(cx);
        let drawn = super::super::parts_fold::drawn;
        assert!(!drawn(cx, Role::Tooltip, "Pull request #2210 Show the merge line in a Session"), "no card until the pointer rests");
        rest_on(cx, "Pull request #2210 Show the merge line in a Session");
        assert!(drawn(cx, Role::Tooltip, "Pull request #2210 Show the merge line in a Session"), "the card opens");
        for chip in ["Open", "Checks passed", "Review required"] {
            assert!(drawn(cx, Role::Image, chip), "{chip} is a chip of the card");
        }
        for fact in ["Branch: feat/session-merge-line", "Opened: marta", "Job: Fix the merge line freshness chip, Working", "Next: Enable auto-merge"] {
            assert!(!super::super::parts_fold::drawn_like(cx, Role::Group, fact).is_empty(), "{fact} is a fact of the card");
        }
    }

    #[gpui::test]
    fn resting_on_an_issue_row_opens_its_card_with_its_facts(cx: &mut gpui::TestAppContext) {
        let (_view, cx) = issues_job(cx);
        let drawn = super::super::parts_fold::drawn;
        rest_on(cx, "Issue #3290 Merge line freshness chip stays green when stale");
        assert!(drawn(cx, Role::Tooltip, "Issue #3290 Merge line freshness chip stays green when stale"), "the card opens");
        for chip in ["P1", "bug", "bridge"] {
            assert!(drawn(cx, Role::Image, chip), "{chip} is a chip of the card");
        }
        for fact in ["Claimed: nick", "Job: Fix the merge line freshness chip, Working", "Opened: nick"] {
            assert!(!super::super::parts_fold::drawn_like(cx, Role::Group, fact).is_empty(), "{fact} is a fact of the card");
        }
    }
}
