//! The views he saved on the Ideas tab, kept for each project on this Mac beside the list's own files (`jobs::deck_file`):
//! `native-ideas-views`, one object of project id to its views, read and written through `ipc`'s typed codec.
//!
//! Fleet has no place for a saved view, so Bridge keeps them. The live app reads the file the first time a live screen is made
//! and writes it a moment after each change, off the main thread. A walk, a mock and a test keep them in memory, so they never
//! read or write his.

use std::collections::BTreeMap;
use std::path::PathBuf;

use gpui::{App, AppContext as _, Global};

use super::model::SavedView;
use crate::log::Note;

const FILE: &str = "native-ideas-views";

#[derive(Default)]
struct Saved {
    views: BTreeMap<String, Vec<SavedView>>,
    /// Where it is kept between runs, once a live screen has asked.
    file: Option<PathBuf>,
}

impl Global for Saved {}

fn file() -> Option<PathBuf> {
    crate::jobs::deck_file().map(|deck| deck.with_file_name(FILE))
}

/// Keep the views in the file from here on, reading it the first time. Called as a live screen is made.
pub fn persist(cx: &mut App) {
    if cx.try_global::<Saved>().is_some_and(|held| held.file.is_some()) {
        return;
    }
    let Some(path) = file() else { return };
    let was = match std::fs::read(&path) {
        Ok(bytes) => ipc::decode::<BTreeMap<String, Vec<SavedView>>>("SavedViews", &bytes).unwrap_or_else(|why| {
            Note::warn("the saved views of the Ideas tab could not be read").field("why", format!("{why:?}")).emit();
            BTreeMap::new()
        }),
        Err(_) => BTreeMap::new(),
    };
    let held = cx.default_global::<Saved>();
    for (project, views) in was {
        held.views.entry(project).or_insert(views);
    }
    held.file = Some(path);
}

/// The views saved for `project`, in the order they were saved.
pub fn get(project: &str, cx: &App) -> Vec<SavedView> {
    cx.try_global::<Saved>().and_then(|held| held.views.get(project).cloned()).unwrap_or_default()
}

fn write(cx: &mut App) {
    let held = cx.default_global::<Saved>();
    let Some(path) = held.file.clone() else { return };
    let text = ipc::encode(&held.views).unwrap_or_default();
    cx.background_spawn(async move {
        if let Err(why) = crate::crash::write_atomic(&path, &text) {
            Note::warn("the saved views of the Ideas tab were not kept").field("why", why.to_string()).emit();
        }
    })
    .detach();
}

/// Save `view` for `project`: a view of the same name is replaced where it stands, and a new one goes last.
pub fn save(project: &str, view: SavedView, cx: &mut App) {
    let held = cx.default_global::<Saved>();
    let views = held.views.entry(project.to_string()).or_default();
    match views.iter_mut().find(|one| one.name == view.name) {
        Some(one) => *one = view,
        None => views.push(view),
    }
    write(cx);
}

/// Take the view called `name` away from `project`.
pub fn remove(project: &str, name: &str, cx: &mut App) {
    let held = cx.default_global::<Saved>();
    if let Some(views) = held.views.get_mut(project) {
        views.retain(|one| one.name != name);
    }
    write(cx);
}

/// Forget what is held, in memory only.
#[cfg(test)]
pub fn forget_all(cx: &mut App) {
    cx.set_global(Saved::default());
}
