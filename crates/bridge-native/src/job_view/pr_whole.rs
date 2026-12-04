//! A pull request's files read whole, at its head or its base (`GET /pull_request_file_contents`): a file the
//! forge sent no patch for is drawn from its head, every line added where the file is new.

use std::rc::Rc;

use gpui::{Context, Window};
use ipc::{PullRequestFileStatus, PullRequestSide, RepositoryFile};

use super::JobView;
use crate::diff;

/// The sentence over a file drawn whole because the forge sent no diff for it.
pub(super) const WHOLE_SAID: &str = "The forge sent no diff for this file. These are its lines at the head.";
/// The sentence for a file read whole that holds nothing.
pub(super) const EMPTY_SAID: &str = "The file is empty.";

/// One file of a pull request read whole, at one side.
pub(super) enum Content {
    Reading,
    /// Its text, and where it stands in a diff's place, that text as one hunk.
    Text { text: Rc<str>, whole: Option<Rc<str>> },
    /// Fleet's refusal, in its words.
    Refused(String),
}

/// Where a file read whole is kept: its pull request, side and path.
pub(super) fn content_key(key: &str, side: PullRequestSide, path: &str) -> String {
    let side = match side {
        PullRequestSide::Head => "head",
        PullRequestSide::Base => "base",
    };
    format!("{key}\0{side}\0{path}")
}

/// The query a side is asked by.
fn side_word(side: PullRequestSide) -> &'static str {
    match side {
        PullRequestSide::Head => "head",
        PullRequestSide::Base => "base",
    }
}

impl JobView {
    /// The open pull request's files the forge sent no patch for, read whole at the head: a file removed has none there.
    pub(super) fn want_pull_wholes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.pull_panel() else { return };
        let (Some(key), Some(page)) = (panel.patches_key(), panel.page()) else { return };
        let Some(Ok(patches)) = self.panes.patches.get(&key) else { return };
        let wanted: Vec<(String, bool)> = page
            .files
            .iter()
            .filter(|file| file.status != PullRequestFileStatus::Removed)
            .filter(|file| patches.files.iter().any(|one| one.path == file.path && one.patch.is_none()))
            .map(|file| (file.path.clone(), file.status == PullRequestFileStatus::Added))
            .collect();
        for (path, added) in wanted {
            self.want_pull_content(&key, &path, PullRequestSide::Head, Some(added), window, cx);
        }
    }

    /// `GET /pull_request_file_contents/:repository/:number?path=&side=`, once for each file and side; on mock data
    /// the mock's answer. `whole` is whether the file is new, where it stands in its diff's place.
    pub(super) fn want_pull_content(&mut self, key: &str, path: &str, side: PullRequestSide, whole: Option<bool>, window: &mut Window, cx: &mut Context<Self>) {
        let held = content_key(key, side, path);
        if self.panes.contents.contains_key(&held) {
            return;
        }
        let Some(panel) = self.pull_panel() else { return };
        let (Some(manifest), number) = (panel.pull.manifest.clone(), panel.pull.number) else { return };
        self.panes.contents.insert(held.clone(), Content::Reading);
        if self.fleet.is_none() {
            let read = crate::mock::pull_file_content(key, path, side).unwrap_or_else(|| Err("The forge did not answer for this file".to_string()));
            self.land_content(held, (key.to_string(), path.to_string()), read, whole, cx);
            return;
        }
        let at = (key.to_string(), path.to_string());
        let ask = format!("/pull_request_file_contents/{}/{number}?path={}&side={}", super::wire::encoded(&manifest), super::wire::encoded(path), side_word(side));
        self.get(
            ask,
            window,
            cx,
            Box::new(move |this, answer, _, cx| {
                let read = answer.and_then(|bytes| ipc::decode::<RepositoryFile>("RepositoryFile", &bytes).map_err(|why| why.to_string()));
                this.land_content(held, at, read, whole, cx);
            }),
        );
    }

    /// A file read whole comes in: its text, made into one hunk and coloured off the main thread where it stands in a
    /// diff's place. `at` is its pull request's key and its path.
    fn land_content(&mut self, held: String, at: (String, String), read: Result<RepositoryFile, String>, whole: Option<bool>, cx: &mut Context<Self>) {
        let (key, path) = at;
        let reading = cx.background_executor().spawn(async move {
            match read {
                Ok(RepositoryFile::Text { text, .. }) => {
                    let patch = whole.map(|added| diff::whole_patch(&text, added));
                    let coloured = patch.clone().map(|patch| super::pr_hues::read(path, patch));
                    Ok((text, patch, coloured))
                }
                Ok(RepositoryFile::Picture { .. }) => Err("The file is a picture.".to_string()),
                Err(why) => Err(why),
            }
        });
        let landed = held.clone();
        let task = cx.spawn(async move |this, cx| {
            let held = landed;
            let read = reading.await;
            let _ = this.update(cx, |this, cx| {
                let content = match read {
                    Ok((text, patch, coloured)) => {
                        this.keep_coloured(&key, coloured.into_iter().collect());
                        Content::Text { text: text.into(), whole: patch.map(Into::into) }
                    }
                    Err(why) => Content::Refused(why),
                };
                this.panes.contents.insert(held.clone(), content);
                this.panes.reading.remove(&held);
                cx.notify();
            });
        });
        self.panes.reading.insert(held, task);
    }

    /// The file's text read whole at the head, as one hunk where the forge sent no patch: `None` until it is read.
    pub(super) fn whole_of(&self, key: &str, path: &str) -> Option<Rc<str>> {
        match self.panes.contents.get(&content_key(key, PullRequestSide::Head, path)) {
            Some(Content::Text { whole: Some(whole), .. }) => Some(whole.clone()),
            _ => None,
        }
    }

    /// The head's read of a file the forge sent no patch for, while it stands in the diff's place.
    pub(super) fn whole_read(&self, key: &str, path: &str) -> Option<&Content> {
        self.panes.contents.get(&content_key(key, PullRequestSide::Head, path))
    }
}
