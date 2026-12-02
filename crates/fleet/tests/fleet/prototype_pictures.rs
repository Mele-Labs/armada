//! The claim, written before the code: **the phone asks for a prototype part's pictures; the first ask starts the Mac
//! drawing it and answers `drawing`, a later one answers `drawn` with its states, each state's PNG is served, and a
//! revision drawn once is never drawn again.** `crates/ipc/operations/get_prototype_pictures.toml`.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use api::{HostedSessions, Refusal};
use ipc::{PrototypeDrawing, PrototypePart, PrototypeStateFile, PrototypeStatePicture, SessionId, ShowPrototype};

use fleet_support::feature_pictures::png;
use fleet_support::session_host::{eventually, rig_fitted, Rig};

const SCENE: &str = r#"<scene><state id="empty" title="No Jobs"></state><state id="full" says="Three Jobs"></state></scene>"#;

/// A capture that draws two states once it is let go, and keeps the markup of each part it was asked to draw.
#[derive(Default)]
struct Drawing {
    let_go: AtomicBool,
    drew: Mutex<Vec<String>>,
}

impl fleet::picture_capture::Capture for Drawing {
    fn page(&self, _url: &str, _out: &Path) -> Result<(), String> {
        Err("a test takes no picture".to_string())
    }
    fn walk(&self, _app: &Path, _walk: &str, _out: &Path) -> Result<(), String> {
        Err("a test takes no picture".to_string())
    }
    fn prototype(&self, _app: &Path, part: &Path, out: &Path) -> Result<(), String> {
        while !self.let_go.load(Ordering::SeqCst) {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        let asked: PrototypePart = ipc::decode("the part", &std::fs::read(part).map_err(|why| why.to_string())?).map_err(|why| why.to_string())?;
        self.drew.lock().unwrap().push(asked.markup);
        let states = [("empty", "No Jobs", None, 960, 400), ("full", "full", Some("Three Jobs"), 960, 2400)];
        let mut listed = Vec::new();
        for (at, (id, title, says, width, height)) in states.into_iter().enumerate() {
            let file = format!("{:02}-{id}.png", at + 1);
            std::fs::write(out.join(&file), png(width, height)).map_err(|why| why.to_string())?;
            listed.push(PrototypeStateFile { id: id.into(), title: title.into(), says: says.map(str::to_string), file, width, height });
        }
        std::fs::write(out.join("states.json"), ipc::encode(&listed).unwrap()).map_err(|why| why.to_string())
    }
}

fn rig_drawing(drawing: &Arc<Drawing>) -> Rig {
    let planted = Arc::clone(drawing);
    rig_fitted(move |fittings| fittings.capture = planted)
}

/// The kept build's app, as `--prototype-pictures` is run from.
fn a_native_build(rig: &Rig) {
    let app = fleet::native_walks::running_build(&rig.fleet.host().home).join("Armada.app/Contents/MacOS/Armada");
    std::fs::create_dir_all(app.parent().unwrap()).unwrap();
    std::fs::write(app, "").unwrap();
}

/// The Job's prototype part shown, and the artifact that holds it with the part's revision.
async fn shown(rig: &Rig, id: &SessionId) -> (String, u32) {
    let folder = rig.fleet.scratch_of(id.as_str()).join("scenes");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("ready.html"), SCENE).unwrap();
    let show = ShowPrototype { title: "Ready screen".into(), scene: "ready.html".into(), state: None, for_line: None, session_id: Some(id.clone()) };
    Arc::clone(&rig.fleet).show_prototype(None, show).await.expect("shown");
    let artifacts = rig.fleet.get_job_artifacts(id.clone()).await.unwrap();
    let holding = artifacts.iter().find(|one| one.parts.iter().any(|part| part.id == "ready.html")).expect("the artifact");
    (holding.id.clone(), holding.parts.iter().find(|part| part.id == "ready.html").unwrap().revision)
}

#[tokio::test]
async fn the_first_ask_starts_one_drawing_the_next_reads_the_states_and_a_drawn_revision_is_never_drawn_again() {
    let drawing = Arc::new(Drawing::default());
    let rig = rig_drawing(&drawing);
    a_native_build(&rig);
    let id = rig.start().await;
    let (artifact, revision) = shown(&rig, &id).await;
    let ask = || rig.fleet.get_prototype_pictures(id.clone(), artifact.clone(), "ready.html".into(), revision);

    let first = ask().await.expect("asked");
    assert_eq!((first.drawn, first.states.len(), first.trouble), (PrototypeDrawing::Drawing, 0, None));
    assert_eq!(ask().await.expect("asked again").drawn, PrototypeDrawing::Drawing, "still drawing, and not drawn twice");
    assert!(rig.fleet.get_prototype_picture(id.clone(), artifact.clone(), "ready.html".into(), revision, "empty".into()).await.is_err(), "no picture before it is drawn");

    drawing.let_go.store(true, Ordering::SeqCst);
    eventually(|| async { ask().await.map(|one| one.drawn) == Ok(PrototypeDrawing::Drawn) }).await;
    let drawn = ask().await.expect("drawn");
    assert_eq!(
        drawn.states,
        [
            PrototypeStatePicture { id: "empty".into(), title: "No Jobs".into(), says: None, width: 960, height: 400 },
            PrototypeStatePicture { id: "full".into(), title: "full".into(), says: Some("Three Jobs".into()), width: 960, height: 2400 },
        ]
    );
    assert_eq!(*drawing.drew.lock().unwrap(), [SCENE], "the part's markup, drawn once");

    let picture = rig.fleet.get_prototype_picture(id.clone(), artifact.clone(), "ready.html".into(), revision, "full".into()).await.expect("served");
    assert_eq!(picture, png(960, 2400));
    let Err(Refusal::NotFound(why)) = rig.fleet.get_prototype_picture(id.clone(), artifact.clone(), "ready.html".into(), revision, "gone".into()).await else {
        panic!("a state it has no picture of is not found")
    };
    assert_eq!(why.code, "fleet.prototype_picture_unknown");

    assert_eq!(ask().await.expect("asked once more").drawn, PrototypeDrawing::Drawn);
    assert_eq!(drawing.drew.lock().unwrap().len(), 1, "a drawn revision is read from disk, not drawn again");
}

#[tokio::test]
async fn with_no_native_build_the_drawing_is_trouble_saying_so_and_a_part_it_does_not_hold_is_refused() {
    let drawing = Arc::new(Drawing { let_go: AtomicBool::new(true), ..Drawing::default() });
    let rig = rig_drawing(&drawing);
    let id = rig.start().await;
    let (artifact, revision) = shown(&rig, &id).await;
    let ask = || rig.fleet.get_prototype_pictures(id.clone(), artifact.clone(), "ready.html".into(), revision);

    assert_eq!(ask().await.expect("asked").drawn, PrototypeDrawing::Drawing);
    eventually(|| async { ask().await.map(|one| one.drawn) == Ok(PrototypeDrawing::Trouble) }).await;
    let trouble = ask().await.expect("asked").trouble.expect("why");
    assert!(trouble.contains("no native build on this Mac"), "{trouble}");
    assert!(drawing.drew.lock().unwrap().is_empty(), "nothing was drawn");

    let Err(Refusal::Unacceptable(why)) = rig.fleet.get_prototype_pictures(id.clone(), artifact.clone(), "other.html".into(), 1).await else { panic!("refused") };
    assert_eq!(why.code, "fleet.prototype_part_unknown");
    let Err(Refusal::Unacceptable(why)) = rig.fleet.get_prototype_pictures(id.clone(), artifact.clone(), "ready.html".into(), revision + 1).await else { panic!("refused") };
    assert_eq!(why.code, "fleet.prototype_part_unknown");
    let Err(Refusal::Unacceptable(why)) = rig.fleet.get_prototype_pictures(id.clone(), "nope".into(), "ready.html".into(), revision).await else { panic!("refused") };
    assert_eq!(why.code, "fleet.artifact_not_held");
}
