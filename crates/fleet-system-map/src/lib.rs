//! A project's system map: what it is made of and how the parts reach each other, read from its own files with no model.
//! `docs/practices/protocol/projects.md`, *The system map*. A crate of its own below Fleet, armada-b6yr.3.
//!
//! **Detection is table-driven and read-only**: `detect` finds the parts, `pieces` the pieces of each, `edges` what reaches
//! what, `levels` draws the three levels, `answers` the nine sections of a part. A repository's map is held per `HEAD`, so a
//! read after the first costs nothing until a commit lands.
//!
//! [`SystemMaps`] answers what needs only the store; what reaches the repositories Fleet serves, tracking or the Jobs'
//! writes stays in Fleet's `system_map`, which reads it and hands it in. `mapping`, `modules` and `floor_files` are the
//! feature library's too, and Fleet re-exports them there.

pub mod answers;
pub mod detect;
pub mod edges;
pub mod floor_files;
pub mod folder;
pub mod levels;
pub mod librarian;
pub mod mapping;
pub mod model;
pub mod modules;
pub mod pieces;
pub mod repo;
pub mod scanning;
pub mod tables;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use api::Refusal;
use fleet_context::Context;
use ipc::{SystemMap, WireError};

use self::levels::{Found, Ground};
use self::model::{Mapped, Part};
use self::repo::{KitServer, Repo};
use crate::mapping::FeatureMap;

const NO_PART: &str = "fleet.system_part_unknown";
const NO_FEATURE: &str = "fleet.system_feature_unknown";

/// One repository of a project, as it is read.
pub struct Member {
    pub manifest: String,
    pub root: PathBuf,
    /// The folders the project picked in it, `/`-separated from its root. Empty for the whole of it.
    pub folders: Vec<String>,
    pub kit: Vec<KitServer>,
}

/// The system maps of Fleet's projects, read with the store, the clock and the run id it is handed.
pub struct SystemMaps {
    ctx: Context,
}

/// `git` run in `root`, whichever repository the caller's own environment names. Fleet's `files::git_in` is the same.
pub fn git_in(root: &Path) -> Command {
    let mut git = Command::new("git");
    git.current_dir(root)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE");
    git
}

/// The layout of the repository at `root` with its tracked files' sizes. **Blocking**: the caller runs it off the main thread.
pub fn layout_with_files(root: &Path) -> modules::Layout {
    modules::Layout { files: floor_files::tracked(root), ..modules::read(root) }
}

fn held() -> &'static Mutex<BTreeMap<String, (String, Arc<Mapped>)>> {
    static HELD: OnceLock<Mutex<BTreeMap<String, (String, Arc<Mapped>)>>> = OnceLock::new();
    HELD.get_or_init(Mutex::default)
}

/// The commit the checkout stands at, empty where git will not say.
fn head_of(root: &Path) -> String {
    crate::git_in(root)
        .args(["rev-parse", "HEAD"])
        .output()
        .ok()
        .filter(|out| out.status.success())
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Kit's servers, each given to the part whose folder it runs in or whose module its command names.
fn kit_of(repo: &Repo, parts: &[Part]) -> Vec<(usize, KitServer)> {
    let mut out = Vec::new();
    for server in &repo.kit {
        let by_dir = server.dir.as_deref().and_then(|dir| {
            parts.iter().position(|part| part.wire.paths.iter().any(|path| model::holds(path, dir.trim_start_matches("./")) && path.trim_matches('/') != "."))
        });
        let by_text = || {
            parts.iter().position(|part| {
                part.modules.iter().any(|module| {
                    let module = &repo.layout.modules[*module];
                    server.serve.split_whitespace().any(|word| word.trim_matches('"') == module.name) || (!module.root.is_empty() && server.serve.contains(&module.root))
                })
            })
        };
        if let Some(part) = by_dir.or_else(by_text) {
            out.push((part, server.clone()));
        }
    }
    out
}

/// The modules of the HTTP servers nobody runs from here that no other part reaches by a route or by its crate's name.
fn unheard_apis(det: &detect::Detected, pieces: &[model::Piece], edges: &[model::Edge]) -> BTreeSet<usize> {
    let mut out = BTreeSet::new();
    for (at, part) in det.parts.iter().enumerate().filter(|(_, part)| part.api) {
        let heard = edges.iter().any(|edge| {
            let to = match edge.to {
                model::Node::Piece(piece) => pieces[piece].part,
                model::Node::Part(part) => part,
            };
            to == at && pieces[edge.from].part != at && !det.parts[pieces[edge.from].part].api
        });
        if !heard {
            out.extend(part.modules.iter().copied());
        }
    }
    out
}

/// The map of one repository, held per `HEAD` and per the folders read. **Blocking**: the caller runs it off the main thread.
fn mapped(member: &Member) -> Arc<Mapped> {
    let key = std::iter::once(member.root.to_string_lossy().into_owned()).chain(member.folders.iter().cloned()).collect::<Vec<_>>().join("\n");
    let head = head_of(&member.root);
    if !head.is_empty() {
        if let Some((at, map)) = held().lock().unwrap_or_else(PoisonError::into_inner).get(&key) {
            if *at == head {
                return Arc::clone(map);
            }
        }
    }
    let repo = Repo::read(&member.manifest, &member.root, member.kit.clone(), &member.folders);
    let mut det = detect::detect(&repo, &BTreeSet::new());
    let mut pieces = pieces::pieces(&repo, &mut det);
    let mut reach = edges::reach(&repo, &det, &pieces);
    // An HTTP server no client names a route of is the code of whatever runs it, so it is read again as a library.
    let unheard = unheard_apis(&det, &pieces, &reach.edges);
    if !unheard.is_empty() {
        det = detect::detect(&repo, &unheard);
        pieces = pieces::pieces(&repo, &mut det);
        reach = edges::reach(&repo, &det, &pieces);
    }
    let kit = kit_of(&repo, &det.parts);
    let mut parts = det.parts;
    // A server nobody runs from here is named for the service that serves it.
    for link in reach.links.iter().filter(|link| link.label.as_deref() == Some("served by")) {
        let service = parts.iter().find(|part| part.wire.id == link.to).map(|part| part.wire.name.clone());
        if let (Some(service), Some(api)) = (service, parts.iter_mut().find(|part| part.api && part.wire.id == link.from)) {
            api.wire.name = format!("{service} API");
        }
    }
    let map = Arc::new(Mapped { manifest: member.manifest.clone(), folders: member.folders.clone(), parts, pieces, edges: reach.edges, links: reach.links, files: repo.layout.files, kit, routes: reach.routes, asks: reach.asks });
    if !head.is_empty() {
        held().lock().unwrap_or_else(PoisonError::into_inner).insert(key, (head, Arc::clone(&map)));
    }
    map
}

impl SystemMaps {
    pub fn new(ctx: Context) -> SystemMaps {
        SystemMaps { ctx }
    }

    /// The repositories of a project, `members` as Fleet read them, mapped off the main thread.
    pub async fn read_maps(&self, members: Vec<Member>) -> Result<Vec<Arc<Mapped>>, Refusal> {
        tokio::task::spawn_blocking(move || members.iter().map(mapped).collect())
            .await
            .map_err(|why| Refusal::Unacceptable(WireError::raised("fleet.system_map_unreadable", format!("reading the system map stopped: {why}"), self.ctx.run_id())))
    }

    /// `get_system_map`, over the project's repositories mapped.
    pub async fn map_read(&self, project: String, maps: &[Arc<Mapped>], part: Option<String>, feature: Option<String>, lit: Option<String>) -> Result<SystemMap, Refusal> {
        let (features, filed, additions, librarian_at) = self.ground(&project, maps).await?;
        let map = FeatureMap::new(features.clone(), filed);
        let in_map = |feature: &str, file: &str| map.filed_of(feature).any(|one| one == file);
        let ground = Ground { project: &project, maps, features: &features, filed: &in_map, additions: &additions, librarian_at };
        let feature_of = |slug: &str| features.iter().find(|one| one.slug == slug).ok_or_else(|| Refusal::NotFound(WireError::raised(NO_FEATURE, format!("the project holds no feature `{slug}`"), self.ctx.run_id())));
        if let Some(slug) = feature {
            return Ok(ground.level_three(feature_of(&slug)?));
        }
        match part {
            None => match lit {
                Some(slug) => Ok(ground.level_one_lit(feature_of(&slug)?)),
                None => Ok(ground.level_one()),
            },
            Some(id) => match ground.find(&id) {
                Some(Found::Detected { repo, part }) => Ok(ground.level_two(repo, part)),
                Some(Found::Added(_)) => Ok(ground.level_one()).map(|one| SystemMap { part: Some(id), parts: Vec::new(), links: Vec::new(), ..one }),
                None => Err(Refusal::NotFound(WireError::raised(NO_PART, format!("the map holds no part `{id}`"), self.ctx.run_id()))),
            },
        }
    }
}

/// Level one of the map of the checkout at `root` with `feature` lit, for the tests.
pub fn read_lit_for_test(root: &Path, manifest: &str, feature: &store::KeptFeature) -> SystemMap {
    let maps = vec![mapped(&Member { manifest: manifest.to_string(), root: root.to_path_buf(), folders: Vec::new(), kit: Vec::new() })];
    let features = vec![feature.clone()];
    let filed = |_: &str, _: &str| false;
    Ground { project: "p", maps: &maps, features: &features, filed: &filed, additions: &[], librarian_at: None }.level_one_lit(feature)
}

/// Level one of a project of several checkouts, each `(root, manifest)`, for the tests.
pub fn read_several_for_test(members: &[(&Path, &str)]) -> SystemMap {
    let maps: Vec<Arc<Mapped>> = members.iter().map(|(root, manifest)| mapped(&Member { manifest: (*manifest).to_string(), root: root.to_path_buf(), folders: Vec::new(), kit: Vec::new() })).collect();
    let filed = |_: &str, _: &str| false;
    Ground { project: "p", maps: &maps, features: &[], filed: &filed, additions: &[], librarian_at: None }.level_one()
}

/// One level of the map of the checkout at `root`, for the tests: no store, no Fleet, features given.
pub fn read_for_test(root: &Path, manifest: &str, part: Option<&str>, feature: Option<&store::KeptFeature>) -> SystemMap {
    read_in_for_test(root, manifest, &[], part, feature)
}

/// [`read_for_test`] of a project that picked `folders` of the repository.
pub fn read_in_for_test(root: &Path, manifest: &str, folders: &[&str], part: Option<&str>, feature: Option<&store::KeptFeature>) -> SystemMap {
    let folders = folders.iter().map(|folder| (*folder).to_string()).collect();
    let maps = vec![mapped(&Member { manifest: manifest.to_string(), root: root.to_path_buf(), folders, kit: Vec::new() })];
    let features: Vec<store::KeptFeature> = feature.cloned().into_iter().collect();
    let filed = |_: &str, _: &str| false;
    let ground = Ground { project: "p", maps: &maps, features: &features, filed: &filed, additions: &[], librarian_at: None };
    match (feature, part.and_then(|id| ground.find(id))) {
        (Some(feature), _) => ground.level_three(feature),
        (None, Some(Found::Detected { repo, part })) => ground.level_two(repo, part),
        _ => ground.level_one(),
    }
}
