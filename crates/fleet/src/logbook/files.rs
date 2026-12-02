//! The Logbook written where a repository's Armada configuration is kept: the place chosen for its
//! remembered runs, `crate::run_memory`. `docs/concepts/logbook.md`, and `fleet_logbook::kept`
//! for the files' shape and what a write takes in from them.
//!
//! **Fleet's half**: where each file goes, a folder or a bucket, and reading and writing it there.

use std::path::PathBuf;
use std::sync::Arc;

use fleet_logbook::kept::{read_file, write_file, FOLDER};
use store::LogSection;

use crate::daemon::Fleet;
use crate::run_memory::{cloud, places};

/// Where one section's file goes.
enum At {
    File(PathBuf),
    Object(adapters::BucketAddress, String),
}

impl Fleet {
    /// Write a repository's section to its place and the habits and machine sections to Kit's
    /// folder. Quiet on every failure: the store holds the record, and the next write tries again.
    pub async fn logbook_written(&self, root: &str) {
        let kit = PathBuf::from(&self.host().kit_home);
        let held = self.kept_place(root).await.ok().flatten();
        let repo = match places::where_kept(&kit, held.as_ref()).1 {
            places::Where::Folder(base) => Some(At::File(places::file_for(&base, FOLDER, root))),
            places::Where::Bucket(address, _) => Some(At::Object(address, places::object_for(FOLDER, root))),
            places::Where::Nowhere(_) => None,
        };
        let shared = |name: &str| At::File(kit.join(FOLDER).join(format!("{name}.toml")));
        let sections = [
            (LogSection::Repo, repo),
            (LogSection::Habits, Some(shared("habits"))),
            (LogSection::Machine, Some(shared("machine"))),
        ];
        for (section, at) in sections {
            if let Some(at) = at {
                let _ = self.logbook_section_written(root, section, at).await;
            }
        }
    }

    async fn logbook_section_written(&self, root: &str, section: LogSection, at: At) -> Result<(), String> {
        let key = match section {
            LogSection::Repo => places::key_of(root),
            LogSection::Habits | LogSection::Machine | LogSection::Project => String::new(),
        };
        let text = match &at {
            At::File(path) => read_file(path)?,
            At::Object(address, object) => {
                let (reaching, address, object) = (Arc::clone(self.reaching()), address.clone(), object.clone());
                let bytes = cloud::blocking(move || reaching.bucket(&address)?.get(&object)).await.map_err(|fault| fault.said().to_string())?;
                bytes.map(|bytes| String::from_utf8(bytes).map_err(|_| String::from("it is not text"))).transpose()?
            }
        };
        let text = self.logbooks().kept_merged(section, &key, root, text.as_deref()).await?;
        match at {
            At::File(path) => write_file(&path, &text),
            At::Object(address, object) => {
                let reaching = Arc::clone(self.reaching());
                cloud::blocking(move || reaching.bucket(&address)?.put(&object, text.as_bytes()))
                    .await
                    .map_err(|fault| fault.said().to_string())
            }
        }
    }
}
