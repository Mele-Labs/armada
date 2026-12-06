//! The Design place on Fleet: a project's library read off the main thread, and his answer to a proposed component, with the
//! mapping from the wire's components to the ones the place draws.

use chrono::{DateTime, Utc};
use gpui::{App, Task};
use serde::de::IgnoredAny;

use super::model::{Change, Component, File, Kind, Specimen, Standing, State, Used};
use crate::settings::wire::{body, request, Ask, Refused};

/// `GET /sessions/design_library?project=`. `crates/ipc/operations/get_design_library.toml`.
pub fn library(port: u16, project: &str, cx: &App) -> Task<Result<ipc::DesignLibrary, Refused>> {
    request(port, Ask::Get(format!("/sessions/design_library?project={}", crate::link::percent_encoded(project))), "DesignLibrary", cx)
}

/// `POST /sessions/component/answer`, answered 204. `crates/ipc/operations/answer_component.toml`.
pub fn answer(port: u16, answered: &ipc::AnswerComponent, cx: &App) -> Task<Result<Option<IgnoredAny>, Refused>> {
    request(port, Ask::Post("/sessions/component/answer".into(), body(answered)), "AnswerComponent", cx)
}

/// How many minutes ago `at` was; none where it is no instant.
fn minutes_since(at: &ipc::Instant, now: DateTime<Utc>) -> Option<u32> {
    let at = DateTime::parse_from_rfc3339(at.as_str()).ok()?;
    Some((now - at.with_timezone(&Utc)).num_minutes().clamp(0, i64::from(u32::MAX)) as u32)
}

/// How long ago, in its largest unit, as the fixtures say it: `5m`, `2h`, `6d`.
pub fn said_ago(minutes: u32) -> String {
    match minutes {
        0..=59 => format!("{minutes}m"),
        60..=1439 => format!("{}h", minutes / 60),
        _ => format!("{}d", minutes / 1440),
    }
}

/// A Used in chip for each feature slug, titled from the feature library the app holds. A slug it has no title for says the slug.
pub fn used(slugs: &[String], title_of: &dyn Fn(&str) -> Option<String>) -> Vec<Used> {
    slugs.iter().map(|slug| Used { slug: slug.clone(), title: title_of(slug).unwrap_or_else(|| slug.clone()) }).collect()
}

/// A component as the place draws it, from what Fleet answered.
pub fn component(wire: &ipc::DesignComponent, title_of: &dyn Fn(&str) -> Option<String>, now: DateTime<Utc>) -> Component {
    let entry = &wire.component;
    let states: Vec<State> = entry.states.iter().map(|state| State { label: state.label.clone(), specimen: Specimen::from_key(&state.specimen) }).collect();
    let changes: Vec<Change> = wire
        .changes
        .iter()
        .map(|change| Change {
            number: change.number,
            title: change.title.clone(),
            job: change.job.clone(),
            ago: said_ago(minutes_since(&change.merged_at, now).unwrap_or(0)),
            repository: change.repository.clone(),
            manifest: change.manifest.as_str().to_string(),
        })
        .collect();
    let (standing, minutes_ago) = match &wire.standing {
        ipc::ComponentStanding::Proposed { by_title, at, changes_asked, .. } => {
            let minutes = minutes_since(at, now).unwrap_or(0);
            (Standing::Proposed { by: by_title.clone(), ago: said_ago(minutes), changes_asked: *changes_asked }, minutes)
        }
        // One nothing has changed sorts last by recency.
        ipc::ComponentStanding::Library => (Standing::Library, wire.changes.first().and_then(|change| minutes_since(&change.merged_at, now)).unwrap_or(u32::MAX)),
    };
    Component {
        name: entry.name.clone(),
        kind: match entry.kind {
            ipc::ComponentKind::Block => Kind::Block,
            ipc::ComponentKind::Card => Kind::Card,
            ipc::ComponentKind::Part => Kind::Part,
        },
        standing,
        minutes_ago,
        face: states.first().map_or(Specimen::Blank, |state| state.specimen.on_card()),
        states,
        used_in: used(&entry.used_in, title_of),
        files: entry.files.iter().map(|file| File { path: file.path.clone(), holds: file.holds.clone() }).collect(),
        tokens: entry.tokens.clone(),
        changes,
    }
}

/// The components of a library, in the order Fleet gave them.
pub fn components(library: &ipc::DesignLibrary, title_of: &dyn Fn(&str) -> Option<String>, now: DateTime<Utc>) -> Vec<Component> {
    library.components.iter().map(|wire| component(wire, title_of, now)).collect()
}
