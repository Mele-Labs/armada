//! What the finder and the viewer ask of the files: the operations, and the global that answers them. Fleet answers
//! them in the live app (`fleet.rs`), and the mock in a walk (`mock::files`).

use std::sync::Arc;

use gpui::{App, Global, ImageFormat, SharedString};

/// Where a file is: a repository of the project, by the id a Job names it by, or anywhere on this Mac.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Root {
    Repository(String),
    Mac,
}

/// A file: its root, and its path inside it. On the Mac the path is whole, led by `/` or `~`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub root: Root,
    pub path: String,
}

/// A repository of the project, as the finder names it on a row.
#[derive(Clone, Debug)]
pub struct Repository {
    pub id: String,
    pub name: SharedString,
}

/// Which copy of a repository is shown: the person's own checkout, or a live Job's worktree.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Copy {
    Checkout,
    Job(String),
}

/// One copy the switch offers, with its branch.
#[derive(Clone, Debug)]
pub struct CopyChoice {
    pub copy: Copy,
    pub branch: SharedString,
    /// The Job's title, for a Job's copy.
    pub job: Option<SharedString>,
}

/// What a file holds.
#[derive(Clone)]
pub enum Body {
    Text(String),
    Picture(Arc<gpui::Image>),
    /// A file that is there but will not be shown: why, as a fact.
    Refused(&'static str),
}

/// Why a file that is there will not be shown, by the word Fleet refused it with; none for a path with no file.
pub fn refused_for(word: &str) -> Option<&'static str> {
    match word {
        "too_big" => Some("Too big to open"),
        "binary" => Some("Not a text file"),
        "unreadable" => Some("Could not be read"),
        _ => None,
    }
}

/// A file read, with the stamp a save must still match.
#[derive(Clone)]
pub struct Read {
    pub body: Body,
    pub stamp: u64,
}

/// What a save came to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    /// Written, with the new stamp; `told` where a Job's agent was told what changed.
    Kept { stamp: u64, told: bool },
    /// The copy changed since it was read, so nothing was written.
    Stale,
    /// Nothing was written, for another reason: Fleet's words, or why it could not be asked.
    Failed(String),
}

/// The operations, answered off the main thread.
pub trait Files: Send + Sync {
    /// The repositories of `project`, or the lone repository the window is on, or every one with neither.
    fn repositories(&self, project: Option<&str>, lone: Option<&str>) -> Vec<Repository>;
    /// The paths of a repository's checkout that hold `query`'s letters, asked again as he types.
    fn find(&self, repository: &str, query: &str) -> Vec<String>;
    /// The checkout first, then each live Job's copy of the repository.
    fn copies(&self, repository: &str) -> Vec<CopyChoice>;
    fn read(&self, place: &Place, copy: &Copy) -> Option<Read>;
    fn save(&self, place: &Place, copy: &Copy, text: &str, stamp: u64) -> Saved;
    /// A new Job that starts from the edit saved to the checkout's file; the checkout is put back. The Job's title, or
    /// why none started.
    fn start_job(&self, place: &Place) -> Result<SharedString, String>;
}

/// The answerer in force.
pub struct Source(pub Arc<dyn Files>);

impl Global for Source {}

pub fn source(cx: &App) -> Arc<dyn Files> {
    cx.global::<Source>().0.clone()
}

/// A picture's format by its extension; none for any other file.
pub fn picture_format(path: &str) -> Option<ImageFormat> {
    let extension = path.rsplit_once('.')?.1.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "svg" => ImageFormat::Svg,
        "webp" => ImageFormat::Webp,
        _ => return None,
    })
}
