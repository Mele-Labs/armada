//! A file, found and shown: ⌘P (or ⌘O) opens the finder from anywhere, and the file opens in the viewer, as a view
//! tab of the Job in front or over the place he is in. One entry, [`open`], serves the finder, a path pressed in a
//! Job's thread, and a caller that hosts the viewer in a pane of its own.

pub mod files;
mod colour;
mod finder;
mod fleet;
mod viewer;

use std::sync::Arc;

use gpui::{div, prelude::*, AnyElement, App, Entity, Global, Window};

use crate::job_view::{JobView, ViewPane, ViewTab};
use crate::keymap::Act;

pub use files::Root;
use files::{Copy, Place};
use finder::Finder;
pub use viewer::Viewer;

/// Where an opened file stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Placement {
    /// Over the place he is in; Esc gives the place back.
    Over,
    /// A view tab of this Job.
    Tab(String),
    /// In a split pane the caller hosts: [`open`] hands the viewer back and places it nowhere.
    Beside,
}

/// What stands over the window now: the finder, and the viewer opened over the place.
#[derive(Default)]
struct Up {
    finder: Option<Entity<Finder>>,
    viewer: Option<Entity<Viewer>>,
}

impl Global for Up {}

/// The Job on screen, as the Job view says; a file found then opens as its tab.
struct InFront(Option<String>);

impl Global for InFront {}

/// The mock answers the finder and the viewer in every window but the live app's.
pub fn use_mock(cx: &mut App) {
    cx.set_global(files::Source(Arc::new(crate::mock::files::MockFiles::default())));
}

/// Fleet answers the finder and the viewer in the live app.
pub fn use_fleet(fleet: &Entity<crate::fleet::FleetConnection>, cx: &mut App) {
    fleet::install(fleet, cx);
}

/// ⌘P and ⌘O from any focus, a text box's included, as `history::bind` takes ⌘[.
pub fn bind(cx: &mut App) {
    crate::screens::on_job_shown(|job, _, cx| cx.set_global(InFront(job)), cx);
    cx.on_action(|key: &Act, cx: &mut App| {
        if !key.is("find_file") && !key.is("open_file") {
            return cx.propagate();
        }
        if !cx.has_global::<files::Source>() {
            return cx.propagate();
        }
        let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) else { return };
        // The key is being dispatched inside this window's own update, so the finder waits until it is over.
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| find(window, cx));
        });
    });
}

/// Open the finder, over whatever has the keys.
pub fn find(window: &mut Window, cx: &mut App) {
    if cx.try_global::<Up>().is_some_and(|up| up.finder.is_some()) {
        return;
    }
    let finder = cx.new(|cx| Finder::new(window, cx));
    cx.default_global::<Up>().finder = Some(finder);
    window.refresh();
}

/// The finder closed: the keys go back where they were.
pub(crate) fn finder_closed(window: &mut Window, cx: &mut App) {
    if let Some(up) = cx.try_global::<Up>() {
        if up.finder.is_some() {
            cx.global_mut::<Up>().finder = None;
        }
    }
    window.refresh();
}

/// Where a file found opens: as a tab of the Job on screen, else over the place.
pub(crate) fn placement_now(cx: &App) -> Placement {
    match cx.try_global::<InFront>().and_then(|front| front.0.clone()) {
        Some(job) if JobView::live(cx).is_some() => Placement::Tab(job),
        _ => Placement::Over,
    }
}

/// Open `path` of `root`, at a line or with a range marked, where `placement` says. The viewer, where one was made.
pub fn open(root: Root, path: &str, lines: Option<(u32, u32)>, placement: Placement, window: &mut Window, cx: &mut App) -> Option<Entity<Viewer>> {
    let place = Place { root, path: path.to_string() };
    match placement {
        Placement::Over => {
            // A file opened over another takes its place, and Esc still returns to where he was before either.
            let held = cx.try_global::<Up>().and_then(|up| up.viewer.clone());
            let back = held.as_ref().and_then(|viewer| viewer.read(cx).back.clone()).or_else(|| window.focused(cx));
            let viewer = cx.new(|cx| Viewer::new(place, lines, Copy::Checkout, viewer::Hosted::Over, back, window, cx));
            cx.default_global::<Up>().viewer = Some(viewer.clone());
            viewer.update(cx, |viewer, cx| viewer.take_keys(window, cx));
            window.refresh();
            Some(viewer)
        }
        Placement::Tab(job) => {
            let view = JobView::live(cx)?;
            Some(view.update(cx, |view, cx| in_job(view, place, lines, &job, window, cx)))
        }
        Placement::Beside => {
            let copy = Copy::Checkout;
            Some(cx.new(|cx| Viewer::new(place, lines, copy, viewer::Hosted::Beside, None, window, cx)))
        }
    }
}

/// A file a Job named, from inside the Job view's own update, as a view tab of Job `job` in the pane that holds its
/// thread. The tab of the same file is put in its place.
pub(crate) fn open_in_job(view: &mut JobView, root: Root, path: &str, lines: Option<(u32, u32)>, job: &str, window: &mut Window, cx: &mut gpui::Context<JobView>) -> Entity<Viewer> {
    in_job(view, Place { root, path: path.to_string() }, lines, job, window, cx)
}

fn in_job(view: &mut JobView, place: Place, lines: Option<(u32, u32)>, job: &str, window: &mut Window, cx: &mut gpui::Context<JobView>) -> Entity<Viewer> {
    // Opened from inside a Job, the copy shown first is that Job's own; the viewer reads the checkout where the Job
    // holds no copy of the file's repository, as it learns off the main thread.
    let copy = match &place.root {
        Root::Repository(_) => Copy::Job(job.to_string()),
        Root::Mac => Copy::Checkout,
    };
    let id = format!("file:{}:{}", root_key(&place.root), place.path);
    let title = gpui::SharedString::from(name_of(&place.path).to_string());
    let viewer = cx.new(|cx| Viewer::new(place, lines, copy, viewer::Hosted::Tab, None, window, cx));
    let tab = ViewTab { id, title, glyph: "file", view: viewer.clone().into(), menu: Vec::new(), closing: None, closed: None, renamed: None };
    view.open_view_tab_in(job, ViewPane::Thread, tab, true, cx);
    let keys = viewer.clone();
    window.defer(cx, move |window, cx| keys.update(cx, |viewer, cx| viewer.take_keys(window, cx)));
    viewer
}

/// Where a path a Job named stands, given the Job's repository and the folder of its copy: a path inside the copy, or
/// one not led by `/` or `~`, is the repository's own; any other is this Mac's. A Job of no repository names files of
/// this Mac only, its own under its folder.
pub(crate) fn place_in_job(repository: Option<&str>, cwd: &str, path: &str) -> Option<(Root, String)> {
    let folder = cwd.trim_end_matches('/');
    if path.is_empty() {
        return None;
    }
    if path == "~" || path.starts_with("~/") {
        return Some((Root::Mac, path.to_owned()));
    }
    if path.starts_with('/') {
        let inside = (!folder.is_empty()).then(|| path.strip_prefix(folder)?.strip_prefix('/')).flatten();
        return Some(match (repository, inside) {
            (Some(repository), Some(rest)) if !rest.is_empty() => (Root::Repository(repository.to_owned()), rest.to_owned()),
            _ => (Root::Mac, path.to_owned()),
        });
    }
    let path = path.strip_prefix("./").unwrap_or(path);
    match repository {
        Some(repository) => Some((Root::Repository(repository.to_owned()), path.to_owned())),
        None if !folder.is_empty() => Some((Root::Mac, format!("{folder}/{path}"))),
        None => None,
    }
}

/// The viewer over the place shut, from inside its own update: the keys go back to `back`, where he was.
pub(crate) fn viewer_closed(back: Option<gpui::FocusHandle>, window: &mut Window, cx: &mut App) {
    if cx.has_global::<Up>() {
        cx.global_mut::<Up>().viewer = None;
    }
    if let Some(back) = back {
        window.focus(&back, cx);
    }
    window.refresh();
}

/// Whether the finder or the viewer over the place is up: Settings lets ⌘P go to it then.
pub fn is_up(cx: &App) -> bool {
    cx.try_global::<Up>().is_some_and(|up| up.finder.is_some() || up.viewer.is_some())
}

/// Whether the keys are in the finder or the viewer over the place: both are drawn at the window's root, so a walk that
/// hands keys back to its screen leaves them here.
pub fn holds_keys(window: &Window, cx: &App) -> bool {
    let Some(up) = cx.try_global::<Up>() else { return false };
    let finder = up.finder.as_ref().is_some_and(|finder| finder.read(cx).holds_keys(window, cx));
    let viewer = up.viewer.as_ref().is_some_and(|viewer| viewer.read(cx).holds_keys(window, cx));
    finder || viewer
}

/// The viewer over the place and the finder over everything, for the window's root to draw last.
pub fn over(_window: &Window, cx: &App) -> Option<AnyElement> {
    let up = cx.try_global::<Up>()?;
    if up.finder.is_none() && up.viewer.is_none() {
        return None;
    }
    Some(div().absolute().top_0().left_0().size_full().children(up.viewer.clone()).children(up.finder.clone()).into_any_element())
}

/// A path with its lines, as `path:12` or `path:12-20`; the lines are 1-based.
pub fn parse_lines(typed: &str) -> (&str, Option<(u32, u32)>) {
    let name_at = typed.rfind('/').map_or(0, |at| at + 1);
    let Some(colon) = typed[name_at..].find(':').map(|at| name_at + at) else { return (typed, None) };
    let (path, lines) = (&typed[..colon], &typed[colon + 1..]);
    let parsed = match lines.split_once('-') {
        Some((from, to)) => from.parse().ok().zip(to.parse().ok()).filter(|(from, to)| from <= to),
        None => lines.parse().ok().map(|line| (line, line)),
    };
    match parsed {
        Some(lines) if lines.0 > 0 => (path, Some(lines)),
        _ => (typed, None),
    }
}

fn root_key(root: &Root) -> &str {
    match root {
        Root::Repository(id) => id,
        Root::Mac => "mac",
    }
}

pub(crate) fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// What a file is, by its name: the glyph its rows wear and the colour of that glyph.
pub(crate) fn kind_of(path: &str) -> (&'static str, crate::look::Token) {
    use crate::look::token;
    let extension = name_of(path).rsplit_once('.').map(|(_, extension)| extension.to_ascii_lowercase()).unwrap_or_default();
    if files::picture_format(path).is_some() {
        return ("image", crate::syntax::Hue::Number.token());
    }
    match extension.as_str() {
        "md" | "markdown" => ("file-text", crate::syntax::Hue::String.token()),
        "rs" | "ts" | "tsx" | "js" | "py" | "go" | "swift" => ("file", crate::syntax::Hue::Keyword.token()),
        "toml" | "json" | "yml" | "yaml" => ("file", crate::syntax::Hue::Type.token()),
        _ => ("file", token::FG_MUTED),
    }
}

#[cfg(test)]
mod tests {
    use super::{kind_of, name_of, parse_lines, place_in_job, Root};

    #[test]
    fn file_view_parse_lines_reads_a_line_and_a_range() {
        assert_eq!(parse_lines("src/cart.rs:12"), ("src/cart.rs", Some((12, 12))));
        assert_eq!(parse_lines("src/cart.rs:12-20"), ("src/cart.rs", Some((12, 20))));
        assert_eq!(parse_lines("src/cart.rs"), ("src/cart.rs", None));
    }

    #[test]
    fn file_view_parse_lines_keeps_a_path_whose_lines_do_not_read() {
        for typed in ["cart.rs:0", "cart.rs:20-12", "cart.rs:", "cart.rs:x", "cart.rs:3-"] {
            assert_eq!(parse_lines(typed), (typed, None), "{typed}");
        }
        // A colon in a folder's name is not a line.
        assert_eq!(parse_lines("a:b/cart.rs"), ("a:b/cart.rs", None));
        assert_eq!(parse_lines("a:b/cart.rs:4"), ("a:b/cart.rs", Some((4, 4))));
    }

    #[test]
    fn file_view_place_in_job_reads_a_called_path_as_the_repository_s_or_this_mac_s() {
        let web = |path: &str| Some((Root::Repository("sample-web".into()), path.to_string()));
        let mac = |path: &str| Some((Root::Mac, path.to_string()));
        let job = Some("sample-web");
        assert_eq!(place_in_job(job, "/s/slot-3", "crates/api/src/router.rs"), web("crates/api/src/router.rs"));
        assert_eq!(place_in_job(job, "/s/slot-3", "./src/main.rs"), web("src/main.rs"));
        assert_eq!(place_in_job(job, "/s/slot-3", "/s/slot-3/src/checkout/cart.rs"), web("src/checkout/cart.rs"));
        assert_eq!(place_in_job(job, "/s/slot-3/", "/s/slot-3/src/main.rs"), web("src/main.rs"), "a folder written with its last slash");
        assert_eq!(place_in_job(job, "/s/slot-3", "/s/slot-30/src/main.rs"), mac("/s/slot-30/src/main.rs"), "a folder whose name only starts the same");
        assert_eq!(place_in_job(job, "/s/slot-3", "/Users/user/.claude/plans/plan.md"), mac("/Users/user/.claude/plans/plan.md"));
        assert_eq!(place_in_job(job, "/s/slot-3", "~/.zshrc"), mac("~/.zshrc"));
        assert_eq!(place_in_job(None, "/work/notes", "todo.md"), mac("/work/notes/todo.md"), "a Job of no repository");
        assert_eq!(place_in_job(None, "/work/notes", "/work/notes/todo.md"), mac("/work/notes/todo.md"));
        assert_eq!(place_in_job(None, "", "todo.md"), None, "nowhere to read it from");
        assert_eq!(place_in_job(job, "/s/slot-3", ""), None);
    }

    #[test]
    fn file_view_kind_of_names_pictures_markdown_and_code() {
        assert_eq!(name_of("docs/a/README.md"), "README.md");
        assert_eq!(kind_of("shots/one.PNG").0, "image");
        assert_eq!(kind_of("docs/README.md").0, "file-text");
        assert_eq!(kind_of("src/cart.rs").0, "file");
        assert_eq!(kind_of("Makefile").0, "file");
    }
}
