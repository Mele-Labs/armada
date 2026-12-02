//! The librarian's `pictures` part: one picture a feature, of the screen its files are tied to, taken with no window on his
//! screen. `docs/concepts/feature-catalog.md`, *Pictures*.
//!
//! **A feature's screen is the one its newest picture shows**, a Job's or the librarian's, and where it has none, the page
//! its files route to in a web app (`route_of`). A screen he took off the feature with Not this feature is never taken
//! again for it. **A page is taken on the project's running server**, at the picture's path; a native screen is the walk
//! of that name in Armada's kept build. The librarian's take replaces its own last take of the same screen, never a Job's,
//! and a screen whose app stands at the commit of that take is not taken again.
//!
//! **Fleet's half.** `fleet_feature_library::picture_taking` has what needs only the store; what stays here reaches a hosted Session, a model, the forge,
//! a repository or a project's session.

use std::collections::BTreeSet;
use std::path::PathBuf;
use store::{picture_by, KeptFeature, KeptPicture, WriteError};
use super::pictures::{file_of, folder, png_size, write_file};
use super::reading::Loaded;
use crate::daemon::Fleet;

pub use fleet_feature_library::picture_taking::*;

impl Fleet {
    /// Where `project`'s app can be reached now, its repositories at `roots`.
    async fn reach_of(&self, project: &str, roots: &[PathBuf]) -> Reach {
        let repositories = {
            let store = self.store().lock().await;
            self.feature_library().repositories_of(project, &self.projects_held(), || self.copy_read_in(&store, project))
        };
        let web = web_of(&self.server_list().servers, &repositories);
        let native = match roots.iter().any(|root| root.join("crates/bridge-native/Cargo.toml").is_file()) {
            false => None,
            true => {
                let build = crate::native_walks::running_build(&self.host().home);
                let app = build.join("Armada.app/Contents/MacOS/Armada");
                let builds = crate::runtime::support_dir(&self.host().home).join(crate::kept_builds::BUILDS);
                let commit = crate::kept_builds::kept_at(&builds, crate::kept_builds::CURRENT).map(|kept| kept.commit).unwrap_or_default();
                app.is_file().then_some((app, commit))
            }
        };
        Reach { web, native }
    }

    /// The `pictures` part for `project`: one picture a feature tied to a screen its app can be reached on.
    pub(super) async fn pictures_taken(&self, project: &str, roots: &[PathBuf]) -> Result<Taken, WriteError> {
        let reach = self.reach_of(project, roots).await;
        let tracked: Vec<String> = match reach.web.is_some() {
            false => Vec::new(),
            true => {
                let roots = roots.to_vec();
                tokio::task::spawn_blocking(move || roots.iter().flat_map(|root| super::floor_files::tracked(root)).map(|(path, _)| path).collect()).await.unwrap_or_default()
            }
        };
        // Each feature's screen and the librarian's own last take of it, read at once.
        let mut asked: Vec<(KeptFeature, Screen, Option<KeptPicture>)> = Vec::new();
        {
            let store = self.store().lock().await;
            let loaded = Loaded::read(&store, project)?;
            for feature in loaded.map.features().iter().filter(|one| one.state != store::feature_state::PENDING) {
                let pictures = store.feature_pictures(&feature.id)?;
                let refused: BTreeSet<Screen> = pictures.iter().filter(|one| one.removed_at.is_some()).filter_map(screen_of).collect();
                let standing: Vec<&KeptPicture> = pictures.iter().filter(|one| one.removed_at.is_none()).collect();
                let screen = standing.first().and_then(|one| screen_of(one)).or_else(|| routed(feature, &loaded, &tracked).map(Screen::Page));
                let Some(screen) = screen.filter(|screen| !refused.contains(screen)) else { continue };
                let last = standing.iter().find(|one| one.taken_by == picture_by::LIBRARIAN && screen_of(one).as_ref() == Some(&screen)).map(|one| (*one).clone());
                asked.push((feature.clone(), screen, last));
            }
        }
        let mut taken = Taken { screens: asked.len(), ..Taken::default() };
        let home = self.host().home.clone();
        for (feature, screen, last) in asked {
            let (url, walk, commit) = match (&screen, &reach.web, &reach.native) {
                (Screen::Page(path), Some((root, commit)), _) => (format!("{root}{path}"), String::new(), commit.clone()),
                (Screen::Walk(name), _, Some((_, commit))) => (String::new(), name.clone(), commit.clone()),
                _ => continue,
            };
            taken.tied += 1;
            if last.as_ref().is_some_and(|last| !commit.is_empty() && last.at_commit == commit) {
                taken.current += 1;
                continue;
            }
            let id = self.mint().ulid().as_str().to_lowercase();
            let file = file_of(project, &feature.id, &id);
            let out = folder(&home).join(format!("{file}.taking"));
            let (capture, app, target) = (self.capture(), reach.native.as_ref().map(|(app, _)| app.clone()), if walk.is_empty() { url.clone() } else { walk.clone() });
            let shot = tokio::task::spawn_blocking(move || -> Result<Vec<u8>, String> {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|why| why.to_string())?;
                }
                let made = match app.filter(|_| !walk.is_empty()) {
                    Some(app) => capture.walk(&app, &target, &out),
                    None => capture.page(&target, &out),
                };
                let read = made.and_then(|()| std::fs::read(&out).map_err(|why| format!("it left no picture: {why}")));
                let _ = std::fs::remove_file(&out);
                read
            })
            .await
            .unwrap_or_else(|why| Err(why.to_string()));
            let (bytes, (width, height)) = match shot.and_then(|bytes| png_size(&bytes).map(|size| (bytes, size)).ok_or_else(|| "it left no PNG".to_string())) {
                Ok(read) => read,
                Err(why) => {
                    taken.failed.push(why);
                    continue;
                }
            };
            let size = bytes.len() as u64;
            let (writing, at) = (home.clone(), file.clone());
            if let Err(why) = tokio::task::spawn_blocking(move || write_file(&folder(&writing), &at, &bytes)).await.unwrap_or_else(|why| Err(std::io::Error::other(why))) {
                taken.failed.push(why.to_string());
                continue;
            }
            let kept = KeptPicture {
                id,
                feature_id: feature.id.clone(),
                project: project.to_string(),
                file,
                url: if let Screen::Page(_) = screen { url } else { String::new() },
                screen: if let Screen::Walk(name) = &screen { name.clone() } else { String::new() },
                at_commit: commit,
                taken_at: self.now().as_str().to_string(),
                width,
                height,
                bytes: size,
                job: String::new(),
                taken_by: picture_by::LIBRARIAN.to_string(),
                removed_at: None,
                removed_why: String::new(),
            };
            let mut store = self.store().lock().await;
            store.keep_feature_picture(&kept)?;
            if let Some(last) = last {
                if store.forget_librarian_picture(&last.id)? {
                    let _ = std::fs::remove_file(folder(&home).join(&last.file));
                }
            }
            taken.took += 1;
        }
        Ok(taken)
    }
}
