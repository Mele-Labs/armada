//! settings.json's claim, end to end over a real Fleet and a real file: a save
//! from the wire is written and reaches the next admission, a hand edit is
//! taken without a restart and said on the stream, a bad one is refused with
//! the last good settings left in force, a `null` puts the default back, and a
//! first start carries what the store saved into the file.
//!
//! **Here and not in `crates/acceptance`**: the claim is a file on disk and an
//! admission turn, and that crate writes no file and cannot turn a Fleet.

use std::collections::BTreeMap;
use std::sync::Arc;

use config::settings::Supplied;
use ipc::{SaveSettings, SettingValue, SettingsList};
use testkit::{FakeHarness, FakeJudge, FakeWorkProduct, Sketch};

use fleet::daemon::Fittings;
use fleet::slots::Concurrency;
use crate::daemon::fitted_with;
use crate::daemon::one;
use fleet::test_support::tmp::TempDir;

/// What the composition root supplies, as a fixture would: the fittings'
/// own models and harness, four Checks, and the prompts Fleet ships.
pub fn supplied() -> Supplied {
    use config::settings as s;
    fleet::prompts::supplied(Supplied::new())
        .integer(s::CHECKS_AT_ONCE, 4)
        .words(s::HARNESS_AGENT, "a-harness")
        .words(s::HARNESS_BINARY_PATH, "the-agent")
        .list(s::MODELS_ROSTER, &["a-model", "another-model"])
        .words(s::MODELS_DEFAULT, "a-model")
        .words(s::MODELS_SESSION, "a-model")
        .words(s::MODELS_REVIEW, "a-model")
        .words(s::MODELS_REVIEW_HARNESS, "a-harness")
        .words(s::MODELS_JUDGE_HARNESS, "a-harness")
        .words(s::MODELS_JUDGE, "a-model")
        .words(s::MODELS_PROPOSER, "a-model")
        .words(s::MODELS_RETRO, "another-model")
        .words(s::MODELS_SECOND_OPINION, "another-model")
        .words(s::MODELS_ACCOUNT, "a-model")
        .words(s::PLAN_DOWNSHIFT_TO, "another-model")
        .harnesses(&["a-harness"])
}

/// The file a fixture's Fleet reads, beside its store.
pub fn settings_file_in(home: &TempDir) -> std::path::PathBuf {
    home.path().join("settings.json")
}

/// Fittings whose Drones keep working, shipping the bound settings.json ships.
pub fn fitted(home: &TempDir) -> Fittings {
    let mut fittings = fitted_with(
        home,
        FakeWorkProduct::changed(&["src/parse.rs"]),
        FakeHarness::running("/bin/sh", &["-c", "echo BUSY; sleep 30"]),
    );
    fittings.starting().workflows = one(testkit::resolved(&[Sketch {
        id: "implement",
        label: "Implement",
        evidence_type: Some("diff"),
        gates: &[],
        judged_on: &[],
        scope: None,
    }]));
    fittings.judge = Arc::new(FakeJudge::that_fails("no model is asked about this"));
    fittings.concurrency = Concurrency::of(2);
    fittings
}

pub fn changing(key: &str, value: Option<SettingValue>) -> SaveSettings {
    SaveSettings { changes: BTreeMap::from([(key.to_string(), value)]) }
}

pub fn one_of<'a>(list: &'a SettingsList, key: &str) -> &'a ipc::Setting {
    list.settings.iter().find(|one| one.key == key).expect(key)
}

pub fn store_in(home: &TempDir) -> store::Store {
    store::Store::open(&home.path().join("armada.db")).expect("a store")
}
