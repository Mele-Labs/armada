//! **`show_window` on a port a server in another slot holds** opens the window and tells the Job which
//! slot serves the page, since what answers there is that slot's code (armada-a4ew).
//! `crates/fleet/src/session_host/window_port.rs`.

use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

use api::Sessions;
use ipc::{SessionId, SessionRow, SessionVoice, ShowWindow};

use fleet_support::native_walk::leased;
use fleet_support::session_gate::in_its_slot;
use fleet_support::session_host::Rig;
use fleet_support::peer::Placing;

/// A real server run from `at`, on a port the system picks, ended when dropped.
struct Server {
    child: Child,
    port: u16,
}

impl Server {
    fn in_folder(at: &Path) -> Self {
        let mut child = Command::new("python3")
            .args(["-u", "-m", "http.server", "0", "--bind", "127.0.0.1"])
            .current_dir(at)
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .expect("python3 runs");
        let mut line = String::new();
        BufReader::new(child.stdout.take().expect("its output")).read_line(&mut line).expect("it says where it serves");
        // `Serving HTTP on 127.0.0.1 port 53124 (http://127.0.0.1:53124/) ...`
        let port = line.split(" port ").nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|port| port.parse().ok());
        Self { child, port: port.unwrap_or_else(|| panic!("a port in {line:?}")) }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What Fleet told the Job, once the walk notice loop has looked.
async fn told(rig: &Rig, id: &SessionId) -> Vec<String> {
    rig.fleet.walk_builds_driven().await;
    rig.rows(id)
        .await
        .into_iter()
        .filter_map(|row| match row {
            SessionRow::Message { from: SessionVoice::Session { title, .. }, text, .. } if title == "Fleet" => Some(text),
            _ => None,
        })
        .collect()
}

/// A Job holding slot-1, with a server run from `slot` of its repository.
async fn shown_from(slot: u32) -> (Rig, SessionId, Server, String) {
    let (rig, id) = in_its_slot(&Placing::nothing()).await;
    leased(&rig, &id).await;
    let folder = adapter_traits::slot_path(&rig.root, slot);
    std::fs::create_dir_all(&folder).expect("a slot");
    let server = Server::in_folder(Path::new(&folder));
    let url = format!("http://localhost:{}/?walk=depot", server.port);
    rig.fleet
        .show_window(None, ShowWindow { url: url.clone(), session_id: Some(id.clone()), ..Default::default() })
        .await
        .expect("the window opens");
    (rig, id, server, url)
}

#[tokio::test]
async fn a_window_on_a_port_another_slots_server_holds_opens_and_the_job_is_told_which_slot_serves_it() {
    let (rig, id, server, url) = shown_from(2).await;

    assert!(rig.rows(&id).await.iter().any(|row| matches!(row, SessionRow::Window { url: shown, .. } if *shown == url)), "it opened");
    let said = told(&rig, &id).await;
    let said = said.iter().find(|text| text.contains(&url)).unwrap_or_else(|| panic!("the Job was told: {said:?}"));
    assert!(said.contains("slot-2") && said.contains(&format!("port {}", server.port)), "{said}");
    assert!(said.contains("Start your own server") && said.contains("show_window"), "{said}");
}

#[tokio::test]
async fn a_window_on_its_own_slots_server_tells_the_job_nothing() {
    let (rig, id, _server, url) = shown_from(1).await;

    let said = told(&rig, &id).await;
    assert!(said.iter().all(|text| !text.contains(&url)), "{said:?}");
}

#[test]
fn only_an_address_on_this_mac_with_a_port_is_checked() {
    use fleet::session_host::window_port::local_port;
    assert_eq!(local_port("http://localhost:5417/?walk=x"), Some(5417));
    assert_eq!(local_port("http://127.0.0.1:80"), Some(80));
    assert_eq!(local_port("http://[::1]:3000/a#b"), Some(3000));
    assert_eq!(local_port("http://localhost/"), None);
    assert_eq!(local_port("https://example.com:8443/"), None);
    assert_eq!(local_port("armada://walk/sidebar"), None);
}
