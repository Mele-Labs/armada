//! What the Design place works out from Fleet's library, and from a specimen's key, with no window.

use chrono::{DateTime, Utc};

use super::live;
use super::mock;
use super::model::{Kind, Specimen, Standing};

fn at(text: &str) -> ipc::Instant {
    ipc::Instant::carried(text)
}

fn now() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-12-05T12:00:00Z").expect("an instant").with_timezone(&Utc)
}

fn entry(name: &str, kind: ipc::ComponentKind, used_in: &[&str]) -> ipc::ComponentEntry {
    ipc::ComponentEntry {
        name: name.into(),
        kind,
        files: vec![ipc::ComponentFile { path: "crates/bridge-native/src/parts/chip.rs".into(), holds: "Its drawing".into() }],
        tokens: vec!["accent".into()],
        used_in: used_in.iter().map(|slug| slug.to_string()).collect(),
        states: vec![
            ipc::ComponentState { label: "Merged".into(), specimen: "chip:merged".into() },
            ipc::ComponentState { label: "Odd".into(), specimen: "gauge:half".into() },
        ],
    }
}

fn library() -> ipc::DesignLibrary {
    ipc::DesignLibrary {
        components: vec![
            ipc::DesignComponent {
                component: entry("Chip", ipc::ComponentKind::Part, &["vitals", "no-title-here"]),
                standing: ipc::ComponentStanding::Library,
                changes: vec![ipc::ComponentChange {
                    number: 4288,
                    title: "Chip takes a glyph before its word".into(),
                    merged_at: at("2026-12-05T09:30:00Z"),
                    job: "Chip glyphs".into(),
                    repository: "Mele-Labs/armada".into(),
                    manifest: ipc::ManifestId::carried("01HZZZZZZZZZZZZZZZZZZZZZZZ"),
                }],
            },
            ipc::DesignComponent {
                component: entry("Rank", ipc::ComponentKind::Block, &[]),
                standing: ipc::ComponentStanding::Proposed {
                    by_job_id: ipc::SessionId::carried("01HYYYYYYYYYYYYYYYYYYYYYYY"),
                    by_title: "Rank block".into(),
                    at: at("2026-12-05T11:55:00Z"),
                    changes_asked: true,
                },
                changes: Vec::new(),
            },
        ],
    }
}

fn titles(slug: &str) -> Option<String> {
    (slug == "vitals").then(|| "Vitals".to_string())
}

#[test]
fn a_library_becomes_the_components_the_place_draws() {
    let components = live::components(&library(), &titles, now());
    assert_eq!(components.len(), 2);

    let chip = &components[0];
    assert_eq!((chip.name.as_str(), chip.kind, &chip.standing), ("Chip", Kind::Part, &Standing::Library));
    assert_eq!(chip.tokens, ["accent"]);
    assert_eq!((chip.files[0].path.as_str(), chip.files[0].holds.as_str()), ("crates/bridge-native/src/parts/chip.rs", "Its drawing"));
    assert_eq!(chip.states.len(), 2);
    assert_eq!(chip.face, chip.states[0].specimen);
    // The newest merge sets how recent a component in the library is: 2h30m ago.
    assert_eq!(chip.minutes_ago, 150);
    assert_eq!((chip.changes[0].number, chip.changes[0].ago.as_str(), chip.changes[0].repository.as_str()), (4288, "2h", "Mele-Labs/armada"));
    assert_eq!(chip.changes[0].manifest, "01HZZZZZZZZZZZZZZZZZZZZZZZ");

    let rank = &components[1];
    assert_eq!(rank.kind, Kind::Block);
    assert!(rank.proposed());
    assert_eq!(rank.standing, Standing::Proposed { by: "Rank block".into(), ago: "5m".into(), changes_asked: true });
    assert_eq!(rank.minutes_ago, 5);
}

#[test]
fn a_used_in_slug_is_the_feature_title_and_the_slug_where_the_catalog_has_none() {
    let components = live::components(&library(), &titles, now());
    let used: Vec<(&str, &str)> = components[0].used_in.iter().map(|used| (used.slug.as_str(), used.title.as_str())).collect();
    assert_eq!(used, [("vitals", "Vitals"), ("no-title-here", "no-title-here")]);
}

#[test]
fn the_age_is_said_in_its_largest_unit() {
    let said: Vec<String> = [0, 59, 60, 1439, 1440, 8700].into_iter().map(live::said_ago).collect();
    assert_eq!(said, ["0m", "59m", "1h", "23h", "1d", "6d"]);
}

#[test]
fn a_key_with_no_drawing_in_this_build_is_unknown_and_keeps_its_key() {
    let components = live::components(&library(), &titles, now());
    assert_eq!(components[0].states[1].specimen, Specimen::Unknown("gauge:half".into()));
    assert_eq!(components[0].states[1].specimen.key().as_deref(), Some("gauge:half"));
    assert_eq!(Specimen::from_key("chip:purple"), Specimen::Unknown("chip:purple".into()));
    // A page names its document, and a page with no title names nothing.
    assert_eq!(Specimen::from_key("page:Job card"), Specimen::Page("Job card".into()));
    assert_eq!(Specimen::from_key("page:"), Specimen::Unknown("page:".into()));
}

#[test]
fn the_fixtures_and_the_wire_name_a_specimen_by_the_same_key() {
    for component in mock::components() {
        for state in &component.states {
            let key = state.specimen.key().expect("a fixture state is named");
            assert_eq!(Specimen::from_key(&key), state.specimen, "{}: {}", component.name, state.label);
        }
    }
    // The rank lives on its page and stands still on its card.
    assert_eq!(Specimen::from_key("rank").on_card(), Specimen::Rank(crate::job_view::rank::Pose::Rest));
}
