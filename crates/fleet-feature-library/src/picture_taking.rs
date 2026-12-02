//! The librarian's `pictures` part: one picture a feature, of the screen its files are tied to, taken with no window on his
//! screen. `docs/concepts/feature-catalog.md`, *Pictures*.
//!
//! **A feature's screen is the one its newest picture shows**, a Job's or the librarian's, and where it has none, the page
//! its files route to in a web app (`route_of`). A screen he took off the feature with Not this feature is never taken
//! again for it. **A page is taken on the project's running server**, at the picture's path; a native screen is the walk
//! of that name in Armada's kept build. The librarian's take replaces its own last take of the same screen, never a Job's,
//! and a screen whose app stands at the commit of that take is not taken again.

use std::path::PathBuf;

use ipc::{ServerPhase, ServerState};
use store::{KeptFeature, KeptPicture};

use super::reading::Loaded;

/// A screen a feature is tied to.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Screen {
    /// A page of a web app, by its path from the server's root: `/votes?tab=open`.
    Page(String),
    /// A native walk, by its name.
    Walk(String),
}

/// The path from the root of `url`, `/` where it has none.
pub fn path_of(url: &str) -> String {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    match rest.find(['/', '?', '#']) {
        Some(at) if rest[at..].starts_with('/') => rest[at..].to_string(),
        Some(at) => format!("/{}", &rest[at..]),
        None => "/".to_string(),
    }
}

/// The scheme and host of `url`: `http://localhost:3000`.
pub fn origin_of(url: &str) -> String {
    let (scheme, rest) = url.split_once("://").unwrap_or(("http", url));
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    format!("{scheme}://{host}")
}

pub fn screen_of(picture: &KeptPicture) -> Option<Screen> {
    match (picture.url.is_empty(), picture.screen.is_empty()) {
        (false, _) => Some(Screen::Page(path_of(&picture.url))),
        (true, false) => Some(Screen::Walk(picture.screen.clone())),
        (true, true) => None,
    }
}

/// The page a web app serves the file at `path` as, where its framework routes by file: Next's `app/…/page.tsx` and
/// `pages/…`, and SvelteKit's `routes/…/+page.svelte`. `None` for any other file, and for a route with a segment filled
/// in at request time (`[id]`), which has no one address.
pub fn route_of(path: &str) -> Option<String> {
    let segments: Vec<&str> = path.split('/').collect();
    let (last, folders) = segments.split_last()?;
    let (stem, ending) = last.rsplit_once('.')?;
    let script = matches!(ending, "tsx" | "jsx" | "ts" | "js" | "mdx");
    let (at, kind) = folders.iter().enumerate().find_map(|(at, one)| matches!(*one, "app" | "pages" | "routes").then_some((at, *one)))?;
    let mut route: Vec<&str> = folders[at + 1..].iter().copied().filter(|one| !(one.starts_with('(') && one.ends_with(')'))).collect();
    match kind {
        "app" if script && stem == "page" => {}
        "routes" if *last == "+page.svelte" => {}
        "pages" if script && !stem.starts_with('_') && route.first() != Some(&"api") => {
            if stem != "index" {
                route.push(stem);
            }
        }
        _ => return None,
    }
    if route.iter().any(|one| one.starts_with('[') || one.starts_with('@') || one.starts_with('_')) {
        return None;
    }
    Some(format!("/{}", route.join("/")))
}

/// The page a feature's own files route to: the shortest of their routes, the first by name among the shortest.
pub fn routed(feature: &KeptFeature, loaded: &Loaded, tracked: &[String]) -> Option<String> {
    tracked
        .iter()
        .filter(|path| loaded.map.owners(None, path).iter().any(|owner| owner.feature.id == feature.id))
        .filter_map(|path| route_of(path))
        .min_by(|one, other| one.matches('/').count().cmp(&other.matches('/').count()).then_with(|| one.cmp(other)))
}

/// Where the project's app can be reached now: the root of a running web server, and Armada's kept native Bridge.
#[derive(Clone, Debug, Default)]
pub struct Reach {
    /// The server's root and the commit its checkout stood at when it started.
    pub web: Option<(String, String)>,
    /// The kept native Bridge and the commit it was built from.
    pub native: Option<(PathBuf, String)>,
}

/// The running server of `repositories` a page is taken on: a main checkout's before a Job's slot's.
pub fn web_of(servers: &[ServerState], repositories: &[String]) -> Option<(String, String)> {
    let mut serving: Vec<&ServerState> = servers
        .iter()
        .filter(|one| one.phase == ServerPhase::Serving)
        .filter(|one| one.manifest_id.as_ref().is_some_and(|manifest| repositories.iter().any(|held| held == manifest.as_str())))
        .collect();
    serving.sort_by_key(|one| one.checkout.branch.is_some());
    let server = serving.first()?;
    let root = match (server.links.first(), server.ports.first()) {
        (Some(link), _) => origin_of(&link.url),
        (None, Some(port)) => format!("http://localhost:{}", port.port),
        (None, None) => return None,
    };
    Some((root, server.checkout.commit.clone().unwrap_or_default()))
}

/// What a run of the part did.
#[derive(Debug, Default)]
pub struct Taken {
    /// Features tied to a screen the app can be reached on.
    pub tied: usize,
    /// Features tied to a screen, reached or not.
    pub screens: usize,
    pub took: usize,
    /// Screens whose app stands where the last take was.
    pub current: usize,
    /// Why each picture that failed did.
    pub failed: Vec<String>,
}

