//! The claim, written before the code: **a picture an option carries is checked, kept and served by
//! Fleet. A file that is missing, is not the size the picture says, or has a part outside it or two
//! parts of one name is refused by name and keeps nothing; a good one is copied into the Job's own
//! files and `image` becomes the address `GET /sessions/shown` serves it at; a file the Job already
//! showed is served where it is.** `docs/practices/protocol/how-he-works-with-jobs-and-a-question-offered-as-pictures.md`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use api::{HostedSessions, Refusal, Sessions, ShownFile};
use ipc::{
    OptionPicture, PicturePart, SessionId, SetWaitingFor, ShowFile, WaitingAct, WaitingActKind, WaitingInput,
    WaitingOption,
};

use crate::session_host::{rig_placing, Rig};
use fleet::session_host::picture_keeping::address_path;

/// The head of a PNG: its signature and an IHDR of this size. Fleet reads no more of one.
pub fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13];
    bytes.extend(b"IHDR");
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

/// A JPEG of this size: a start, a baseline frame header of three components, an end.
pub fn jpeg(width: u16, height: u16) -> Vec<u8> {
    let mut bytes = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 4, 0, 0, 0xFF, 0xC0, 0, 17, 8];
    bytes.extend(height.to_be_bytes());
    bytes.extend(width.to_be_bytes());
    bytes.extend([3, 1, 0x22, 0, 2, 0x11, 1, 3, 0x11, 1, 0xFF, 0xD9]);
    bytes
}

/// A file in the folder the job runs in.
pub fn plant(rig: &Rig, name: &str, bytes: &[u8]) -> PathBuf {
    let path = Path::new(&rig.root).join(name);
    std::fs::write(&path, bytes).expect("a file in the job's folder");
    std::fs::canonicalize(path).expect("it exists")
}

pub fn part(name: &str, x: u32, y: u32, w: u32, h: u32) -> PicturePart {
    PicturePart { name: name.into(), label: name.to_uppercase(), x, y, w, h }
}

pub fn picture(image: &str, width: u32, height: u32, parts: Vec<PicturePart>) -> OptionPicture {
    OptionPicture { image: image.into(), width, height, parts }
}

pub fn asking(id: &SessionId, picture: OptionPicture) -> SetWaitingFor {
    SetWaitingFor {
        session_id: Some(id.clone()),
        items: vec![WaitingInput {
            approves: false,
            id: "header".into(),
            text: "Which header?".into(),
            act: Some(WaitingAct { kind: WaitingActKind::Answer, target: String::new(), on: None }),
            options: vec![
                WaitingOption { label: "Wide".into(), description: None, picture: Some(picture) },
                WaitingOption { label: "Words only".into(), description: None, picture: None },
            ],
            steps: Vec::new(),
            artifact: None,
        }],
    }
}

pub async fn refused(rig: &Rig, id: &SessionId, picture: OptionPicture) -> ipc::WireError {
    match rig.fleet.waiting_for(None, asking(id, picture)).await {
        Err(Refusal::Unacceptable(refused)) => {
            let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session;
            assert!(record.waiting_for.is_empty(), "a refused picture keeps nothing: {:?}", record.waiting_for);
            refused
        }
        other => panic!("refused with 422, and nothing else: {other:?}"),
    }
}

/// The picture the first option is served with, from the row as a client reads it.
pub async fn served(rig: &Rig, id: &SessionId) -> OptionPicture {
    let record = Arc::clone(&rig.fleet).get_session(id.clone()).await.unwrap().session;
    record.waiting_for[0].options[0].picture.clone().expect("the option keeps its picture")
}
