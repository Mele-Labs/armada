//! A feature's pictures, written before the code: **a Job keeps a picture of a screen it built under its feature, the page
//! carries every standing one newest first and the list its cover, one route serves the bytes, and his Not this feature takes
//! one off and keeps why.** `docs/concepts/feature-catalog.md`, *Pictures*.

use api::{Commands, Features};
use ipc::{AddFeaturePicture, FeatureRow, PictureBy, RemoveFeaturePicture, SessionId};

use crate::agent_starts::{caller, rig, Rig};
use crate::feature_library::VOTING;
use crate::feature_reads::{a_job, page};

/// The bytes of a PNG `width` by `height`: its signature and header, which is all Fleet reads.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&width.to_be_bytes());
    bytes.extend_from_slice(&height.to_be_bytes());
    bytes.extend_from_slice(&[8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

/// `bytes` written in the rig's home as `name`, and where.
pub fn on_disk(rig: &Rig, name: &str, bytes: &[u8]) -> String {
    let path = rig.home.path().join(name);
    std::fs::write(&path, bytes).expect("written");
    path.to_string_lossy().into_owned()
}

pub fn add(id: &SessionId, path: &str, url: Option<&str>, screen: Option<&str>) -> AddFeaturePicture {
    AddFeaturePicture { feature: VOTING.to_string(), path: path.to_string(), url: url.map(str::to_string), screen: screen.map(str::to_string), project: None, session_id: Some(id.clone()) }
}

pub async fn row_of(rig: &Rig, project: &str, slug: &str) -> FeatureRow {
    let listed = rig.fleet.list_features(None, Some(project.to_string())).await.expect("listed");
    listed.areas.into_iter().flat_map(|area| area.features).find(|one| one.slug == slug).expect("the feature")
}

/// Every file under `dir`, at any depth.
pub fn walkdir(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(walkdir(&path));
        } else {
            found.push(path);
        }
    }
    found
}

// The librarian's `pictures` part, with a capture that starts no browser.

/// The capture every rig gets: nothing is taken, so a test that wants a picture plants [`Taking`].
pub struct Unseen;

impl fleet::picture_capture::Capture for Unseen {
    fn page(&self, _url: &str, _out: &std::path::Path) -> Result<(), String> {
        Err("a test takes no picture".to_string())
    }
    fn walk(&self, _app: &std::path::Path, _walk: &str, _out: &std::path::Path) -> Result<(), String> {
        Err("a test takes no picture".to_string())
    }
    fn prototype(&self, _app: &std::path::Path, _part: &std::path::Path, _out: &std::path::Path) -> Result<(), String> {
        Err("a test draws no prototype".to_string())
    }
}

/// A capture that writes a 640 by 400 PNG for every page, and keeps what it was asked.
#[derive(Default)]
pub struct Taking {
    pub asked: std::sync::Mutex<Vec<String>>,
}

impl fleet::picture_capture::Capture for Taking {
    fn page(&self, url: &str, out: &std::path::Path) -> Result<(), String> {
        self.asked.lock().unwrap().push(url.to_string());
        std::fs::write(out, png(640, 400)).map_err(|why| why.to_string())
    }
    fn walk(&self, _app: &std::path::Path, walk: &str, _out: &std::path::Path) -> Result<(), String> {
        self.asked.lock().unwrap().push(format!("walk {walk}"));
        Err("no native Bridge in a test".to_string())
    }
    fn prototype(&self, _app: &std::path::Path, _part: &std::path::Path, _out: &std::path::Path) -> Result<(), String> {
        Err("no native Bridge in a test".to_string())
    }
}

/// `web` serves, with its link at the server's root.
pub const SERVING: &str = r#"version: 1
id: 01FIXTUREMANIFEST
ports:
  web: {}
commands:
  web:
    serve: "/bin/sh -c 'sleep 60'"
    links:
      - url: http://localhost:${port.web}/
        name: The shop
"#;

pub fn rig_taking(taking: &std::sync::Arc<Taking>) -> Rig {
    let planted = std::sync::Arc::clone(taking);
    crate::agent_starts::rigged_fitted(None, None, None, move |fittings| {
        fittings.starting().manifest = config::Manifest::parse(std::path::Path::new("armada.yml"), SERVING).expect("parses");
        fittings.port_range = crate::servers::a_range_of_its_own();
        fittings.capture = planted;
    })
}

/// The `web` server started by hand and serving, and its port.
pub async fn serving(rig: &Rig) -> (String, u16) {
    let started = std::sync::Arc::clone(&rig.fleet).start_server(None, ipc::StartServer { name: "web".into(), checkout: None }, None).await.expect("it starts");
    let id = started.id.clone();
    crate::session_host::eventually(|| async { rig.fleet.server_list().servers.iter().any(|one| one.id == id && one.phase == ipc::ServerPhase::Serving) }).await;
    (started.id, started.ports.first().expect("a port").port)
}

pub async fn pressed(rig: &Rig, project: &str) -> ipc::LibrarianRan {
    rig.fleet.run_librarian(None, ipc::RunLibrarian { project: project.to_string() }).await.expect("ran")
}
