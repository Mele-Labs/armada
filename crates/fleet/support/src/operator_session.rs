//! The Operator as one hosted session: started while its switch is on, in a folder of its own with no
//! repository, ended with the switch, and carried on to a successor that is still the Operator.

use crate::session_host::{eventually, rig_placing, Rig};

pub async fn switched(rig: &Rig, on: bool) {
    let save = ipc::SaveSettings { changes: std::collections::BTreeMap::from([("features.operator".to_string(), Some(ipc::SettingValue::Bool(on)))]) };
    api::Settings::save_settings(rig.fleet.as_ref(), save).await.expect("saved");
}

pub async fn saved(rig: &Rig, name: &str, word: &str) {
    rig.fleet
        .save_preference_now(ipc::SavePreference { name: name.into(), value: false, text: Some(word.into()) })
        .await
        .unwrap_or_else(|why| panic!("{name} {word}: {why:?}"));
}

/// The live Operator's session, in a rig whose one repository is its one project's.
pub async fn live(rig: &Rig) -> Option<String> {
    let all = rig.fleet.operator_sessions().await;
    assert!(all.len() <= 1, "one project, one Operator: {all:?}");
    all.into_iter().next().map(|(_, id)| id)
}
