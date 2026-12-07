//! The smallest client for one op on Fleet's wire: a note on a part he picked, sent as Classic's annotate sends one
//! (`send_notes_to_features`), so Fleet hands it to the live Job on the feature that draws the part, or starts one.

use std::io::{Read as _, Write as _};
use std::net::{Ipv4Addr, SocketAddr, TcpStream};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ipc::{NoteElement, NotePlace, NoteState, NotesRouted, ProtocolId, RepositoryList, SendNotesToFeatures, SessionNote};
use serde::Deserialize;

use crate::{fleet, prefs};

/// Where Fleet says it listens, beside its store.
const RUNTIME_FILE: &str = "fleet.json";
/// The screen every note from the playground names.
const SCREEN: &str = "playground";
/// Classic cuts an element's text to this many characters.
const MOST_TEXT: usize = 200;

/// The part a note is about.
#[derive(Clone, Debug)]
pub struct About {
    pub block: String,
    pub kind: String,
    /// The module it stands in.
    pub home: String,
    /// Its name as he reads it.
    pub name: String,
    /// The layout in force.
    pub layout: String,
    /// The file and line that drew it, where the build keeps them.
    pub drawn: Option<(String, u32)>,
}

/// Why a note was not sent, as the id of the word that says so.
pub type Why = &'static str;

/// The two fields of Fleet's runtime file this reads. A file written before protocol ids reads as one nothing equals.
#[derive(Deserialize)]
struct Runtime {
    #[serde(default)]
    protocol_id: ProtocolId,
    port: u16,
}

/// Send `said` about `about`. Blocks on the network, so it runs off the main thread.
pub fn send(said: &str, about: &About) -> Result<NotesRouted, Why> {
    let runtime = runtime()?;
    let (status, body) = request(runtime.port, "GET", "/repositories", None)?;
    if !(200..300).contains(&status) {
        return Err(refused(status, &body));
    }
    let list = ipc::decode::<RepositoryList>("RepositoryList", &body).map_err(|why| failed("the repositories did not read", why.to_string()))?;
    let here = env!("CARGO_MANIFEST_DIR");
    let repository = list.repositories.iter().find(|one| here.starts_with(&one.root)).or(list.repositories.first()).ok_or("ask.no_repository")?;
    let manifest_id = repository.manifest.as_ref().map(|manifest| manifest.id.clone()).or(repository.implicit_id.clone()).ok_or("ask.no_repository")?;
    let paths = about.drawn.iter().map(|(file, _)| file.clone()).collect();
    let sent = SendNotesToFeatures { manifest_id, project: None, paths, features: prefs::get().ask.features.clone(), words: said.to_string(), notes: vec![note(said, about)] };
    let body = ipc::encode(&sent).map_err(|why| failed("the note did not encode", format!("{why:?}")))?;
    let (status, body) = request(runtime.port, "POST", "/sessions/notes_to_features", Some(body))?;
    if !(200..300).contains(&status) {
        return Err(refused(status, &body));
    }
    ipc::decode::<NotesRouted>("NotesRouted", &body).map_err(|why| failed("Fleet's answer did not read", why.to_string()))
}

/// The note as Classic's annotate writes one on its own screen: his words, then the features, and where he pointed.
fn note(said: &str, about: &About) -> SessionNote {
    let features: Vec<String> = prefs::get().ask.features.iter().map(|slug| format!("Feature: {slug}")).collect();
    let stamp = about.drawn.as_ref().map(|(file, line)| format!("{file}:{line}"));
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
    SessionNote {
        said: format!("{said}\n\n{}", features.join("\n")),
        address: format!("armada://native/{SCREEN}"),
        note_id: Some(format!("mac-{millis}")),
        place: NotePlace {
            component: Some(about.kind.clone()),
            owners: vec![about.home.clone()],
            selector: about.block.clone(),
            element: NoteElement { tag: about.kind.clone(), text: about.name.chars().take(MOST_TEXT).collect(), label: Some(about.name.clone()) },
            nearby: Vec::new(),
            stamp,
            location: format!("/{SCREEN}"),
            screen: Some(SCREEN.to_string()),
            layer: None,
        },
        state: NoteState { selected: vec![format!("layout \"{}\"", about.layout)], ..NoteState::default() },
        crop: None,
        job: Vec::new(),
    }
}

/// Where Fleet listens, if it runs this build's wire.
fn runtime() -> Result<Runtime, Why> {
    let path = fleet::support_dir().ok_or("ask.no_fleet")?.join(RUNTIME_FILE);
    let text = std::fs::read(&path).map_err(|_| "ask.no_fleet")?;
    let runtime: Runtime = ipc::decode("Fleet runtime", &text).map_err(|why| failed("Fleet's runtime file did not read", why.to_string()))?;
    if runtime.protocol_id != ProtocolId::current() {
        return Err("ask.other_fleet");
    }
    Ok(runtime)
}

/// One request over HTTP/1.0, so the answer ends where the connection does and needs no chunk reading. The status
/// and the body.
fn request(port: u16, method: &str, path: &str, body: Option<String>) -> Result<(u16, Vec<u8>), Why> {
    let ask = &prefs::get().ask;
    let at = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&at, Duration::from_millis(ask.connect_ms)).map_err(|_| "ask.no_fleet")?;
    let patience = Some(Duration::from_millis(ask.answer_ms));
    stream.set_read_timeout(patience).and_then(|()| stream.set_write_timeout(patience)).map_err(|why| failed("the connection to Fleet was not set up", why.to_string()))?;
    let body = body.unwrap_or_default();
    let head = format!("{method} {path} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nx-armada-caller: bridge\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n", body.len());
    stream.write_all(head.as_bytes()).and_then(|()| stream.write_all(body.as_bytes())).map_err(|why| failed("the note did not reach Fleet", why.to_string()))?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer).map_err(|why| failed("Fleet did not answer", why.to_string()))?;
    let split = answer.windows(4).position(|four| four == b"\r\n\r\n").ok_or_else(|| failed("Fleet's answer had no end to its head", String::new()))?;
    let status = std::str::from_utf8(&answer[..split]).ok().and_then(|head| head.split_whitespace().nth(1)).and_then(|code| code.parse().ok()).ok_or_else(|| failed("Fleet's answer had no status", String::new()))?;
    Ok((status, answer[split + 4..].to_vec()))
}

fn refused(status: u16, body: &[u8]) -> Why {
    crate::log::warn("Fleet refused a note", [("status", status.to_string().into()), ("said", String::from_utf8_lossy(body).into_owned().into())]);
    "ask.refused"
}

fn failed(what: &'static str, why: String) -> Why {
    crate::log::warn(what, [("why", why.into())]);
    "ask.not_sent"
}

/// `file` as a path from the repository's root, which is how Fleet maps a file to its feature.
pub fn from_root(file: &str) -> String {
    match file.strip_prefix("src/") {
        Some(rest) => format!("crates/armada-mac/src/{rest}"),
        None => file.to_string(),
    }
}
