//! The models the harness offers, through a real Fleet: what it says is served with its
//! facts and a switch each, a roster someone saved switches the rest off, and a harness
//! that cannot answer leaves the built-in names with the reason said.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use api::{Queries, Refusal, Settings};
use ipc::{ModelsRead, OfferedModel, SaveSettings, SettingValue};
use testkit::FakeWorkProduct;

use fleet::daemon::Fleet;
use fleet::models_read::ModelReader;
use fleet_support::daemon::fittings;
use fleet::test_support::tmp::TempDir;

/// A reader that says what it was last told to.
struct Planted(Mutex<Result<Vec<OfferedModel>, String>>);

impl Planted {
    fn saying(answer: Result<Vec<OfferedModel>, String>) -> Arc<Planted> {
        Arc::new(Planted(Mutex::new(answer)))
    }
    fn now_saying(&self, answer: Result<Vec<OfferedModel>, String>) {
        *self.0.lock().expect("not poisoned") = answer;
    }
}

impl ModelReader for Planted {
    fn read(&self) -> Result<Vec<OfferedModel>, String> {
        self.0.lock().expect("not poisoned").clone()
    }
}

fn offered(name: &str, display: &str) -> OfferedModel {
    OfferedModel {
        name: name.to_string(),
        display: display.to_string(),
        version: format!("{name}-9"),
        description: format!("{display}, for a test"),
        efforts: vec!["low".to_string(), "high".to_string()],
        on: true,
    }
}

fn fleet_in(home: &TempDir) -> Fleet {
    Fleet::assembled(fittings(home, FakeWorkProduct::changed(&[])))
}

fn saving(changes: &[(&str, SettingValue)]) -> SaveSettings {
    SaveSettings {
        changes: BTreeMap::from_iter(changes.iter().map(|(key, value)| (key.to_string(), Some(value.clone())))),
    }
}

fn names(of: &[&str]) -> SettingValue {
    SettingValue::List(of.iter().map(|one| SettingValue::Text(one.to_string())).collect())
}

fn word(of: &str) -> SettingValue {
    SettingValue::Text(of.to_string())
}

/// Every model the harness lists is served, with its own facts, and with nothing saved they are all on.
#[tokio::test]
async fn the_models_the_harness_lists_are_served_with_their_facts_all_on_when_no_roster_is_saved() {
    let home = TempDir::new();
    let fleet = fleet_in(&home);
    fleet.reading_models_with(Planted::saying(Ok(vec![
        offered("a-model", "A model 9"),
        offered("another-model", "Another model 9"),
        offered("brand-new", "Brand new 1"),
    ])));

    let served = fleet.list_models(true).await.expect("served");

    assert_eq!(served.read, ModelsRead::Read);
    let rows: Vec<(&str, bool)> = served.offered.iter().map(|row| (row.name.as_str(), row.on)).collect();
    assert_eq!(rows, [("a-model", true), ("another-model", true), ("brand-new", true)]);
    assert_eq!(served.offered[0].display, "A model 9");
    assert_eq!(served.offered[0].version, "a-model-9");
    assert_eq!(served.offered[0].efforts, ["low", "high"]);
    assert_eq!(served.models, ["a-model", "another-model", "brand-new"], "a model nobody wrote down is on");
}

/// A save that leaves a setting naming a model it switches off is refused naming that setting; one
/// that moves them together is taken, and the switched-off model is off for everything that asks.
#[tokio::test]
async fn a_model_switched_off_is_served_off_and_a_setting_naming_it_refuses_the_save() {
    let home = TempDir::new();
    let fleet = fleet_in(&home);
    fleet.reading_models_with(Planted::saying(Ok(vec![offered("a-model", "A"), offered("another-model", "B")])));
    fleet.list_models(true).await.expect("served");

    let refused = fleet
        .save_settings(saving(&[("models.roster", names(&["another-model"]))]))
        .await
        .expect_err("models.default still names a-model");
    let Refusal::Unacceptable(error) = refused else { panic!("{refused:?}") };
    assert_eq!(error.code, "fleet.unacceptable_settings");
    assert!(error.message.contains("a-model") && error.message.contains("models.roster"), "{}", error.message);
    assert_eq!(fleet.list_models(false).await.expect("served").models, ["a-model", "another-model"], "nothing moved");

    let moved: Vec<(&str, SettingValue)> = ["models.default", "models.session", "models.review", "models.judge", "models.proposer", "models.account"]
        .into_iter()
        .map(|key| (key, word("another-model")))
        .chain([("models.roster", names(&["another-model"]))])
        .collect();
    fleet.save_settings(saving(&moved)).await.expect("moved together");

    let served = fleet.list_models(false).await.expect("served");
    let rows: Vec<(&str, bool)> = served.offered.iter().map(|row| (row.name.as_str(), row.on)).collect();
    assert_eq!(rows, [("a-model", false), ("another-model", true)]);
    assert_eq!(served.models, ["another-model"]);
    let roster = config::Roster::of(fleet.models_on());
    let off = core_model::ModelName::new("a-model").expect("a name");
    assert!(!roster.offers(&off), "a definition naming it is refused as the roster refuses");
}

/// The report: a model switched off came back on with no save of the switch, after a build that
/// did not know a key in the file started on it.
#[tokio::test]
async fn a_key_another_build_wrote_leaves_a_model_switched_off_off() {
    let home = TempDir::new();
    std::fs::write(
        fleet_support::settings_json::settings_file_in(&home),
        r#"{"a.key.of.another.build":1,"models.roster":["a-model","another-model"]}"#,
    )
    .expect("written");
    let fleet = fleet_in(&home);
    fleet.reading_models_with(Planted::saying(Ok(vec![offered("a-model", "A"), offered("another-model", "B"), offered("a-third", "C")])));

    let served = fleet.list_models(true).await.expect("served");
    let rows: Vec<(&str, bool)> = served.offered.iter().map(|row| (row.name.as_str(), row.on)).collect();
    assert_eq!(rows, [("a-model", true), ("another-model", true), ("a-third", false)]);
    assert_eq!(served.models, ["a-model", "another-model"]);
}

/// With no answer the built-in names are served bare and the reason is said, then a fresh ask that
/// is answered replaces them.
#[tokio::test]
async fn no_answer_leaves_the_built_in_names_with_the_reason_until_a_fresh_ask_is_answered() {
    let home = TempDir::new();
    let fleet = fleet_in(&home);

    let before = fleet.list_models(false).await.expect("served");
    assert!(matches!(before.read, ModelsRead::NotRead { .. }), "nothing has asked");

    let cannot = Planted::saying(Err("`the-agent` did not answer within 15 seconds".to_string()));
    fleet.reading_models_with(Arc::clone(&cannot) as Arc<dyn ModelReader>);
    let served = fleet.list_models(true).await.expect("served");
    assert_eq!(served.read, ModelsRead::NotRead { why: "`the-agent` did not answer within 15 seconds".to_string() });
    let rows: Vec<(&str, bool, &str)> = served.offered.iter().map(|row| (row.name.as_str(), row.on, row.display.as_str())).collect();
    assert_eq!(rows, [("a-model", true, ""), ("another-model", true, "")], "bare, and on");
    assert_eq!(served.models, ["a-model", "another-model"]);

    cannot.now_saying(Ok(vec![offered("a-model", "A")]));
    assert!(matches!(fleet.list_models(false).await.expect("served").read, ModelsRead::NotRead { .. }), "only a fresh ask reads again");
    let served = fleet.list_models(true).await.expect("served");
    assert_eq!(served.read, ModelsRead::Read);
    assert_eq!(served.models, ["a-model"]);
}

/// A reader whose install can be updated, which counts how often it was asked for its models.
struct Installed {
    install: Mutex<Option<String>>,
    asked: AtomicUsize,
}

impl Installed {
    fn now(&self, install: Option<&str>) {
        *self.install.lock().expect("not poisoned") = install.map(str::to_string);
    }
}

impl ModelReader for Installed {
    fn read(&self) -> Result<Vec<OfferedModel>, String> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let install = self.install().unwrap_or_default();
        Ok(vec![OfferedModel { version: format!("a-model-of-{install}"), ..offered("a-model", "A model") }])
    }
    fn install(&self) -> Option<String> {
        self.install.lock().expect("not poisoned").clone()
    }
}

/// The report: the agent CLI was updated under a running Fleet, which went on offering the models
/// of the one before. Asked once more after the update, and not on a look that finds none.
#[tokio::test]
async fn an_updated_harness_is_asked_for_its_models_again_and_an_unchanged_one_is_not() {
    let home = TempDir::new();
    let fleet = fleet_in(&home);
    let harness = Arc::new(Installed { install: Mutex::new(Some("one".to_string())), asked: AtomicUsize::new(0) });
    fleet.reading_models_with(Arc::clone(&harness) as Arc<dyn ModelReader>);
    fleet.list_models(true).await.expect("served");

    fleet.models_asked_after_an_update().await;
    harness.now(None);
    fleet.models_asked_after_an_update().await;
    assert_eq!(harness.asked.load(Ordering::SeqCst), 1, "the same install, then one that cannot be told");

    harness.now(Some("two"));
    fleet.models_asked_after_an_update().await;
    fleet.models_asked_after_an_update().await;
    assert_eq!(harness.asked.load(Ordering::SeqCst), 2, "once for the update");
    let served = fleet.list_models(false).await.expect("served");
    assert_eq!(served.offered[0].version, "a-model-of-two");
}
