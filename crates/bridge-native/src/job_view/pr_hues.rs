//! A pull request's Files lines coloured by their language, as Reviews colours its diffs: each file read once per
//! patch off the main thread and kept with its split lines, so a file still being read draws plain and fills in.

use std::rc::Rc;

use gpui::Context;
use ipc::PullRequestFilePatches;

use super::pr_files::Parsed;
use super::JobView;
use crate::diff;

/// One file's patch split and coloured off the main thread: what Files keeps of it.
pub(super) struct Read {
    path: String,
    patch: String,
    drawn: diff::Drawn,
    places: Vec<Option<(u64, bool)>>,
    hues: Vec<Option<crate::syntax::Pieces>>,
}

/// `patch` of `path` split as Files splits it, and each line's colours. Off the main thread only.
pub(super) fn read(path: String, patch: String) -> Read {
    let drawn = diff::file_diff_of(&path, Some(&patch), None);
    let lines = drawn.files.first().map(|file| file.lines.as_slice()).unwrap_or_default();
    let places = diff::places(lines);
    let found = crate::syntax::read(&path, lines);
    let hues = lines.iter().map(|line| found.get(&line.text).cloned()).collect();
    Read { path, patch, drawn, places, hues }
}

impl JobView {
    /// Each file of a pull request's patches, or a commit's, coloured off the main thread.
    pub(super) fn colour_pull_patches(&mut self, key: &str, patches: &PullRequestFilePatches, cx: &mut Context<Self>) {
        let files: Vec<(String, String)> = patches.files.iter().filter_map(|one| Some((one.path.clone(), one.patch.clone()?))).collect();
        if files.is_empty() {
            return;
        }
        let reading = cx.background_executor().spawn(async move { files.into_iter().map(|(path, patch)| read(path, patch)).collect::<Vec<_>>() });
        let (held, task_key) = (key.to_string(), format!("{key}\0colour"));
        let done = task_key.clone();
        let task = cx.spawn(async move |this, cx| {
            let read = reading.await;
            let _ = this.update(cx, |this, cx| {
                this.keep_coloured(&held, read);
                this.panes.reading.remove(&done);
                this.recount_files_search(cx);
                cx.notify();
            });
        });
        self.panes.reading.insert(task_key, task);
    }

    /// Files read off the main thread, kept as Files splits them, by `{key}\0{path}`.
    pub(super) fn keep_coloured(&self, key: &str, read: Vec<Read>) {
        let mut parsed = self.panes.parsed.borrow_mut();
        for one in read {
            parsed.insert(format!("{key}\0{}", one.path), Parsed { patch: Some(one.patch), said: None, drawn: Rc::new(one.drawn), places: Rc::new(one.places), hues: Some(Rc::new(one.hues)) });
        }
    }
}
