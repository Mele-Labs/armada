//! Settings › Hidden and off: each panel, place and tab he hid, each part of a Job's row he switched off, each block he
//! took off the Cockpit's home, Step and Needs you and the quick replies he hid for every Job, and each part of Armada he
//! switched off, with the press that brings it back. It keeps nothing of its own: it reads his layout, the row's View, the
//! home's kept layout, the Job views, `thread.look`, the feature switches and the notices no Job is sent, so a Hide from a
//! right press shows here at once.

use gpui::{div, prelude::*, svg, AnyElement, App, Context, FocusHandle, KeyDownEvent, Pixels, Role, SharedString, Window};
use ipc::SettingValue;

use super::layout::REGIONS;
use super::overlay::SettingsOverlay;
use super::view::{card, ghost, ringed, small, tip};
use crate::assets::icon_path;
use crate::home::HomeBlockKind;
use crate::labels::labelled;
use crate::look::{token, Look, Token};

/// What one row brings back.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Off {
    Layout { region: &'static str, id: &'static str },
    /// A part of a Job's row, by its View id.
    Card(&'static str),
    /// A block of the Cockpit's home.
    Block(HomeBlockKind),
    /// Step and Needs you, hidden for every Job.
    Band,
    /// The quick replies, hidden for all Jobs.
    Quick,
    Feature(&'static str),
    Notice(String),
}

/// How a row is off, which its glyph says and its press undoes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Hidden,
    Off,
    NoticeOff,
}

impl State {
    fn glyph(self) -> &'static str {
        match self {
            State::Hidden => "eye-off",
            State::Off | State::NoticeOff => "toggle-left",
        }
    }

    fn tip(self) -> &'static str {
        match self {
            State::Hidden => "Hidden",
            State::Off => "Off",
            State::NoticeOff => "Off for every Job",
        }
    }

    /// Each kind of row keeps its hue, so a glance tells a hidden tab from a switch.
    fn hue(self) -> Token {
        match self {
            State::Hidden => token::KIND_STEP,
            State::Off => token::KIND_GATE,
            State::NoticeOff => token::KIND_SETUP,
        }
    }

    fn act(self) -> &'static str {
        match self {
            State::Hidden => "Show",
            State::Off | State::NoticeOff => "Switch on",
        }
    }
}

struct Line {
    off: Off,
    state: State,
    label: String,
    icon: &'static str,
}

impl Line {
    fn key(&self) -> String {
        match &self.off {
            Off::Layout { region, id } => format!("hidden:layout:{region}:{id}"),
            Off::Card(id) => format!("hidden:card:{id}"),
            Off::Block(kind) => format!("hidden:block:{}", kind.slug()),
            Off::Band => "hidden:band:column".to_string(),
            Off::Quick => "hidden:quick".to_string(),
            Off::Feature(key) => format!("hidden:feature:{key}"),
            Off::Notice(word) => format!("hidden:notice:{word}"),
        }
    }

    /// What VoiceOver and a walk read on the press: "Show Kit", "Switch on Quizzes".
    fn act_name(&self) -> String {
        match self.off {
            // A row's Workflow is not the Workflow tab, so its press says where it is drawn.
            Off::Card(_) => format!("{} {} on Job rows", self.state.act(), self.label),
            _ => format!("{} {}", self.state.act(), self.label),
        }
    }
}

struct Group {
    caption: &'static str,
    lines: Vec<Line>,
}

/// What his own layout hides, region by region, in the registry's order, then what he hid in every Job, the parts of a
/// Job's row and the home's blocks he took off. A group with nothing hidden is left out. `quick_off` is `thread.look`'s
/// `quickOff`, which the overlay's list holds.
fn hidden_groups(quick_off: bool, cx: &App) -> Vec<Group> {
    let mut every = Vec::new();
    if crate::job_view::band_hidden(cx) {
        every.push(Line { off: Off::Band, state: State::Hidden, label: "Step and Needs you".to_string(), icon: "milestone" });
    }
    if quick_off {
        every.push(Line { off: Off::Quick, state: State::Hidden, label: "Quick replies".to_string(), icon: "message-square-quote" });
    }
    let card = crate::jobs::card_parts_off(cx)
        .into_iter()
        .map(|(id, label)| Line { off: Off::Card(id), state: State::Hidden, label: label.to_string(), icon: "sliders-horizontal" })
        .collect();
    let home = crate::home::blocks_hidden(cx)
        .into_iter()
        .map(|kind| Line { off: Off::Block(kind), state: State::Hidden, label: kind.title().to_string(), icon: kind.mark() })
        .collect();
    let laid = REGIONS
        .iter()
        .map(|region| Group {
            caption: region.label,
            lines: region
                .rows
                .iter()
                .filter(|row| super::layout::hidden(region.id, row.id))
                .map(|row| Line { off: Off::Layout { region: region.id, id: row.id }, state: State::Hidden, label: row.label.to_string(), icon: row.icon })
                .collect(),
        })
        .collect::<Vec<_>>();
    laid.into_iter()
        .chain([Group { caption: "Every Job", lines: every }, Group { caption: "Job rows", lines: card }, Group { caption: "Cockpit home", lines: home }])
        .filter(|group| !group.lines.is_empty())
        .collect()
}

/// The feature switches that are off, then the notices no Job is sent, in the order he switched them off.
fn off_groups() -> Vec<Group> {
    let features = crate::switches::FEATURES
        .iter()
        .filter(|(key, _, _)| !crate::switches::on(key))
        .map(|&(key, label, icon)| Line { off: Off::Feature(key), state: State::Off, label: label.to_string(), icon })
        .collect();
    let notices = crate::switches::notices_off()
        .into_iter()
        .map(|word| Line { label: crate::job_parts::words::notice_name(&word), off: Off::Notice(word), state: State::NoticeOff, icon: "message-square-text" })
        .collect();
    [Group { caption: "Features", lines: features }, Group { caption: "Fleet notices", lines: notices }].into_iter().filter(|group| !group.lines.is_empty()).collect()
}

/// The press column: as wide as its longest words, so every press on the page lines up.
fn act_wide(look: &Look) -> Pixels {
    look.length(token::H_CONTROL) * 3.
}

impl SettingsOverlay {
    /// `thread.look` as the overlay's list holds it.
    fn thread_look(&self) -> Option<std::collections::BTreeMap<String, SettingValue>> {
        match self.setting("thread.look").map(|one| &one.value) {
            Some(SettingValue::Map(map)) => Some(map.clone()),
            _ => None,
        }
    }

    /// Whether the quick replies are hidden for all Jobs.
    fn quick_off(&self) -> bool {
        self.thread_look().is_some_and(|look| matches!(look.get("quickOff"), Some(SettingValue::Bool(true))))
    }

    /// Keys for each row drawn now, made before it is drawn. A row hidden later keeps its key.
    pub(super) fn hidden_keys(&mut self, cx: &mut Context<Self>) {
        for line in hidden_groups(self.quick_off(), cx).into_iter().chain(off_groups()).flat_map(|group| group.lines) {
            self.prefs.keys.entry(line.key()).or_insert_with(|| cx.focus_handle().tab_stop(true));
        }
    }

    /// The page's stops, in the order it draws them.
    pub(super) fn hidden_stops(&self, cx: &App) -> Vec<FocusHandle> {
        hidden_groups(self.quick_off(), cx).into_iter().chain(off_groups()).flat_map(|group| group.lines).filter_map(|line| self.prefs.keys.get(&line.key()).cloned()).collect()
    }

    /// Bring one row back. The keys go to the row after it, or the one before where it was last, as the row leaves.
    fn bring_back(&mut self, off: Off, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let stops = self.hidden_stops(cx);
        let here = self.prefs.keys.get(key).and_then(|focus| stops.iter().position(|one| one == focus));
        let next = here.and_then(|at| stops.get(at + 1).or_else(|| at.checked_sub(1).and_then(|before| stops.get(before)))).cloned();
        match off {
            Off::Layout { region, id } => {
                crate::hiding::set_shown(region, id, true, cx);
                // Settings › Layout draws from what it read; it reads his choice as it is now.
                if let Some(Ok(read)) = self.prefs.read.as_mut() {
                    read.layout_choices = ipc::layout::text_of(&super::layout::own());
                }
            }
            Off::Card(id) => crate::jobs::card_part_on(id, cx),
            Off::Block(kind) => crate::home::show_block(kind, cx),
            // Every open Job view takes it back and draws again.
            Off::Band => crate::job_view::show_band(cx),
            Off::Quick => {
                if let Some(mut look) = self.thread_look() {
                    look.insert("quickOff".into(), SettingValue::Bool(false));
                    self.save("thread.look".to_string(), Some(SettingValue::Map(look)), window, cx);
                }
                crate::job_view::quick_on_in_all_jobs(cx);
            }
            Off::Feature(key) => self.save(key.to_string(), Some(SettingValue::Bool(true)), window, cx),
            Off::Notice(word) => crate::hiding::set_notice(&word, true, cx),
        }
        window.focus(&next.unwrap_or_else(|| self.side.clone()), cx);
        cx.notify();
    }

    pub(super) fn render_hidden(&self, look: &Look, window: &Window, cx: &Context<Self>) -> Vec<AnyElement> {
        let hidden = hidden_groups(self.quick_off(), cx);
        let off = off_groups();
        let body = |groups: Vec<Group>, none: &'static str, id: &'static str| -> Vec<AnyElement> {
            if groups.is_empty() {
                return vec![labelled(div().id(id).child(small(look, none, look.color(token::FG_MUTED))), Role::Label, none).into_any_element()];
            }
            groups.into_iter().map(|group| self.hidden_group(group, look, window, cx)).collect()
        };
        vec![
            labelled(card(look, "settings-card-hidden", "Hidden", None, body(hidden, "Nothing is hidden.", "hidden-none")), Role::Region, "Hidden").into_any_element(),
            labelled(card(look, "settings-card-off", "Switched off", None, body(off, "Nothing is switched off.", "off-none")), Role::Region, "Switched off").into_any_element(),
        ]
    }

    fn hidden_group(&self, group: Group, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let caption = div().text_size(look.length(token::TEXT_XS)).line_height(look.length(token::LEADING_XS)).font_weight(gpui::FontWeight(look.number(token::WEIGHT_MEDIUM))).text_color(look.color(token::FG_MUTED)).child(group.caption);
        let rows = group.lines.into_iter().map(|line| self.hidden_row(line, look, window, cx));
        labelled(div().id(SharedString::from(format!("hidden-group-{}", group.caption))).flex().flex_col().gap(look.length(token::SPACE_2)).child(caption).children(rows), Role::List, group.caption).into_any_element()
    }

    fn hidden_row(&self, line: Line, look: &Look, window: &Window, cx: &Context<Self>) -> AnyElement {
        let key = line.key();
        let hue = line.state.hue();
        let mark = svg().flex_none().path(icon_path(line.icon)).size(look.length(token::SPACE_4)).text_color(look.color(token::FG_MUTED));
        let label = div().flex_1().min_w_0().truncate().text_size(look.length(token::TEXT_SM)).line_height(look.length(token::LEADING_SM)).text_color(look.color(token::FG_DEFAULT)).child(line.label.clone());
        // The state, as a filled chip in the row's hue, one press tall so it shares the press's line.
        let chip = div()
            .id(SharedString::from(format!("{key}:state")))
            .flex_none()
            .size(look.length(token::H_CONTROL_SM))
            .flex()
            .items_center()
            .justify_center()
            .rounded(look.length(token::RADIUS_MD))
            .bg(look.color(hue).opacity(0.22))
            .tooltip(tip(line.state.tip()))
            .child(svg().path(icon_path(line.state.glyph())).size(look.length(token::SPACE_4)).text_color(look.color(hue)));
        let chip = labelled(chip, Role::Image, line.state.tip());
        let name = line.act_name();
        let press = self.prefs.keys.get(&key).cloned().map(|focus| {
            let (off, at) = (line.off.clone(), key.clone());
            let (off_keyed, at_keyed) = (line.off.clone(), key.clone());
            let button = ghost(look, SharedString::from(format!("{key}:act")), line.state.act(), false).w(act_wide(look)).justify_center().border_color(look.color(token::BORDER_DEFAULT));
            let button = ringed(look, button, &focus, window)
                .track_focus(&focus)
                .on_click(cx.listener(move |this, _, window, cx| this.bring_back(off.clone(), &at, window, cx)))
                .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        this.bring_back(off_keyed.clone(), &at_keyed, window, cx);
                    }
                }));
            labelled(button, Role::Button, name.clone()).into_any_element()
        });
        let row = div().id(SharedString::from(key.clone())).flex().items_center().gap(look.length(token::SPACE_3)).min_w_0().child(mark).child(label).child(chip).child(div().flex_none().w(act_wide(look)).flex().children(press));
        labelled(row, Role::ListItem, line.label).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::{Entity, TestAppContext, VisualTestContext};

    use super::super::mock::MockFleet;
    use super::super::wire::Wire;

    #[gpui::test]
    fn the_rows_are_what_his_layout_hides_and_what_is_switched_off(cx: &mut TestAppContext) {
        super::super::layout::hold(r#"{"version":1,"rail":{"hidden":["kit","overview"]},"job.tabs":{"hidden":["story"]}}"#);
        crate::switches::hold_feature(crate::switches::QUIZZES, false);
        crate::switches::hold_notices(vec!["pr_merged".into()]);
        let hidden: Vec<(&str, Vec<String>)> = cx.update(|cx| hidden_groups(false, cx)).into_iter().map(|group| (group.caption, group.lines.into_iter().map(|line| line.label).collect())).collect();
        assert_eq!(hidden, [("Job tabs", vec!["Story".to_string()]), ("Places", vec!["Kit".to_string()])], "the Cockpit cannot be hidden, so it is no row");
        let off: Vec<(&str, Vec<String>)> = off_groups().into_iter().map(|group| (group.caption, group.lines.into_iter().map(|line| line.label).collect())).collect();
        assert_eq!(off, [("Features", vec!["Quizzes".to_string()]), ("Fleet notices", vec![crate::job_parts::words::notice_name("pr_merged")])]);
        super::super::layout::hold("");
        crate::switches::hold_feature(crate::switches::QUIZZES, true);
        crate::switches::hold_notices(Vec::new());
        assert!(cx.update(|cx| hidden_groups(false, cx)).is_empty() && off_groups().is_empty());
    }

    /// The window's outermost element, which clears the book of what was drawn each frame, as the app's
    /// own root does. Without it a row drawn before its press is still found after it.
    struct Rooted(Entity<SettingsOverlay>);

    impl Render for Rooted {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            crate::labels::label_root(div().size_full().child(self.0.clone()))
        }
    }

    fn opened(cx: &mut TestAppContext) -> (Entity<SettingsOverlay>, &mut VisualTestContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            crate::look::init(cx);
            crate::keymap::install(&crate::keymap::Rebinding::default(), cx);
        });
        let (root, cx) = cx.add_window_view(|window, cx| Rooted(cx.new(|cx| SettingsOverlay::new(Wire::Mock(Box::new(MockFleet::new())), window, cx))));
        let overlay = cx.update(|_, cx| root.read(cx).0.clone());
        cx.update(|window, cx| {
            overlay.update(cx, |this, cx| {
                this.show(None, false, window, cx);
                this.pick("bridge:hidden", cx);
            })
        });
        for _ in 0..3 {
            draw(cx);
        }
        (overlay, cx)
    }

    fn draw(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    fn drawn(cx: &mut VisualTestContext, role: Role, name: &str) -> bool {
        cx.update(|window, cx| super::super::view::bounds_of(window, cx, role, name).is_some())
    }

    fn press(overlay: &Entity<SettingsOverlay>, key: &str, cx: &mut VisualTestContext) {
        cx.update(|window, cx| {
            let focus = overlay.read(cx).prefs.keys[key].clone();
            window.focus(&focus, cx);
        });
        draw(cx);
        cx.simulate_keystrokes("enter");
        draw(cx);
    }

    #[gpui::test]
    fn each_row_comes_back_from_its_own_press(cx: &mut TestAppContext) {
        let (overlay, cx) = opened(cx);
        assert!(drawn(cx, Role::Label, "Nothing is hidden."));
        assert!(drawn(cx, Role::Label, "Nothing is switched off."));
        // Settings' own list has every switch on; what a right press and a Job's menu hide comes after it.
        super::super::layout::hold(r#"{"version":1,"rail":{"hidden":["kit"]}}"#);
        crate::switches::hold_feature(crate::switches::QUIZZES, false);
        crate::switches::hold_notices(vec!["pr_merged".into()]);
        draw(cx);
        draw(cx);
        let notice = crate::job_parts::words::notice_name("pr_merged");
        assert!(drawn(cx, Role::Button, "Show Kit"));
        assert!(drawn(cx, Role::Image, "Hidden"));
        assert!(drawn(cx, Role::Button, "Switch on Quizzes"));
        assert!(drawn(cx, Role::Image, "Off"));
        assert!(drawn(cx, Role::Button, &format!("Switch on {notice}")));
        assert!(drawn(cx, Role::Image, "Off for every Job"));

        press(&overlay, "hidden:layout:rail:kit", cx);
        assert!(!super::super::layout::hidden("rail", "kit"), "a walk has no Fleet, so the layout is held");
        assert!(!drawn(cx, Role::Button, "Show Kit"));
        assert!(drawn(cx, Role::Label, "Nothing is hidden."));

        press(&overlay, "hidden:notice:pr_merged", cx);
        assert!(crate::switches::notices_off().is_empty());

        press(&overlay, "hidden:feature:features.quizzes", cx);
        assert!(crate::switches::quizzes(), "Fleet's answer switches it on");
        assert!(drawn(cx, Role::Label, "Nothing is switched off."));

        // The quick bar's x, for all Jobs, writes `quickOff` into `thread.look`.
        overlay.update(cx, |this, _| {
            let look = this.list.as_mut().and_then(|list| list.settings.iter_mut().find(|one| one.key == "thread.look")).expect("the mock lists thread.look");
            look.value = SettingValue::Map([("quickOff".to_string(), SettingValue::Bool(true))].into_iter().collect());
        });
        draw(cx);
        draw(cx);
        assert!(drawn(cx, Role::Button, "Show Quick replies"));
        press(&overlay, "hidden:quick", cx);
        assert!(!drawn(cx, Role::Button, "Show Quick replies"), "Fleet's answer holds quickOff false");
        assert!(drawn(cx, Role::Label, "Nothing is hidden."));
    }
}
