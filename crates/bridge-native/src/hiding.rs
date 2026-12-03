//! Hide on a right press, and a notice switched off for every Job, saved from outside Settings. What it hides goes
//! at once; Fleet keeps it in `layout_choices` or `features.noticesOff`, so it is hidden again after a restart. A
//! refusal puts it back and says so. A walk has no Fleet, so there it is held and goes with the window.

use std::collections::BTreeMap;

use gpui::{App, Entity};
use ipc::{SettingValue, SettingsList};

use crate::fleet::FleetConnection;
use crate::settings::wire::{body, request, Ask, Refused};

/// The Fleet a save goes to, where the window has one.
struct Live(Entity<FleetConnection>);

impl gpui::Global for Live {}

pub fn hold_live(fleet: &Entity<FleetConnection>, cx: &mut App) {
    cx.set_global(Live(fleet.clone()));
}

fn port(cx: &App) -> Option<(Entity<FleetConnection>, u16)> {
    let fleet = cx.try_global::<Live>()?.0.clone();
    let port = fleet.read(cx).held().port()?;
    Some((fleet, port))
}

/// His own layout with one row of a region shown or hidden. Rows are kept in the order he hid them.
pub fn shown_in(own: &BTreeMap<String, ipc::layout::Choice>, region: &str, id: &str, shown: bool) -> BTreeMap<String, ipc::layout::Choice> {
    let mut own = own.clone();
    let choice = own.entry(region.to_string()).or_default();
    let mut hidden = choice.hidden.take().unwrap_or_default();
    hidden.retain(|one| one != id);
    if !shown {
        hidden.push(id.to_string());
    }
    choice.hidden = Some(hidden);
    own
}

/// Show or hide one panel, place or tab, as Settings › Layout's switch does.
pub fn set_shown(region: &str, id: &str, shown: bool, cx: &mut App) {
    let before = crate::settings::layout::own();
    let text = ipc::layout::text_of(&shown_in(&before, region, id, shown));
    crate::settings::layout::hold(&text);
    cx.refresh_windows();
    let Some((fleet, port)) = port(cx) else { return };
    let said = body(&ipc::SavePreference { name: "layout_choices".into(), value: false, text: Some(text) });
    let sent = request::<ipc::Preferences>(port, Ask::Post("/preferences/save".into(), said), "Preferences", cx);
    let was = ipc::layout::text_of(&before);
    cx.spawn(async move |cx| {
        let answer = sent.await;
        cx.update(|cx| match answer {
            Ok(preferences) => fleet.update(cx, |fleet, cx| fleet.preferences_saved(preferences, cx)),
            Err(why) => {
                crate::settings::layout::hold(&was);
                cx.refresh_windows();
                why.tell("The layout was not saved", cx);
            }
        });
    })
    .detach();
}

/// One notice word switched on or off for every Job.
pub fn set_notice(word: &str, on: bool, cx: &mut App) {
    let before = crate::switches::notices_off();
    let mut next: Vec<String> = before.iter().filter(|one| *one != word).cloned().collect();
    if !on {
        next.push(word.to_string());
    }
    crate::switches::hold_notices(next.clone());
    cx.refresh_windows();
    let value = SettingValue::List(next.into_iter().map(SettingValue::Text).collect());
    save(crate::switches::NOTICES_OFF, value, move || crate::switches::hold_notices(before), cx);
}

/// `POST /settings/save` with one key. Fleet answers with the whole list, which every switch is read from again.
fn save(key: &str, value: SettingValue, undo: impl FnOnce() + 'static, cx: &mut App) {
    let Some((_, port)) = port(cx) else { return };
    let changes: BTreeMap<String, Option<SettingValue>> = [(key.to_string(), Some(value))].into_iter().collect();
    let sent = request::<SettingsList>(port, Ask::Post("/settings/save".into(), body(&ipc::SaveSettings { changes })), "SettingsList", cx);
    cx.spawn(async move |cx| {
        let answer: Result<SettingsList, Refused> = sent.await;
        cx.update(|cx| match answer {
            Ok(list) => {
                crate::switches::set(&list);
                cx.refresh_windows();
            }
            Err(why) => {
                undo();
                cx.refresh_windows();
                why.tell("The setting was not saved", cx);
            }
        });
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_hidden_joins_the_end_of_its_region_and_shown_leaves_it() {
        let own = ipc::layout::choices(r#"{"version":1,"rail":{"hidden":["kit"]}}"#);
        let hidden = shown_in(&own, "rail", "reviews", false);
        assert_eq!(hidden.get("rail").and_then(|one| one.hidden.clone()), Some(vec!["kit".to_string(), "reviews".to_string()]));
        let again = shown_in(&hidden, "rail", "reviews", false);
        assert_eq!(again.get("rail").and_then(|one| one.hidden.clone()), Some(vec!["kit".to_string(), "reviews".to_string()]), "hidden twice is hidden once");
        let shown = shown_in(&again, "rail", "kit", true);
        assert_eq!(shown.get("rail").and_then(|one| one.hidden.clone()), Some(vec!["reviews".to_string()]));
        let tabs = shown_in(&shown, "job.tabs", "story", false);
        assert_eq!(tabs.get("job.tabs").and_then(|one| one.hidden.clone()), Some(vec!["story".to_string()]));
        assert_eq!(tabs.get("rail").and_then(|one| one.hidden.clone()), Some(vec!["reviews".to_string()]), "another region is left as it was");
    }
}
