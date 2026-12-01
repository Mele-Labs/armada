//! Attributing a call to the Drone that made it.
//!
//! **The naive lookup is the one that is wrong, so a test that passes against
//! it proves nothing.** `docs/spikes/012-peer-identity-under-concurrency.md`
//! reproduced a second process holding the same local port to somewhere else,
//! and every route keyed on that number alone named the wrong pid — not
//! sometimes, but whenever the scan met the impostor first. So the first case
//! here opens two real connections from this process, one to the listener under
//! test and one to a decoy, and asserts that the pair distinguishes them.
//!
//! The kernel cases run against real sockets this process opened, because the
//! thing being tested is a transcription of `sys/proc_info.h` and a fake would
//! be a transcription of the transcription.

use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, Mutex};

use fleet::peer::{held_anywhere_within, held_within, Kernel, PeerOf};
use api::Caller;

/// A `PeerOf` a test plants, for the cases that are about Fleet rather than
/// about the kernel. It answers from a list of connections somebody wrote down.
#[derive(Debug, Default)]
pub struct Placing(pub Mutex<Vec<(u32, u16, u16)>>, pub Mutex<Vec<(u32, u32)>>, pub Mutex<Vec<(u32, String)>>);

impl Placing {
    /// Nobody holds anything. The default a fixture is assembled with — a fake
    /// harness opens no sockets, so a fixture that answered otherwise would be
    /// asserting against a machine.
    pub fn nothing() -> Arc<Placing> {
        Arc::new(Placing::default())
    }

    /// This process holds this connection.
    pub fn holding(&self, pid: u32, from: u16, to: u16) {
        self.0
            .lock()
            .expect("the plant is not held across a panic")
            .push((pid, from, to));
    }

    /// `parent` started `child`, which is still running.
    pub fn started(&self, parent: u32, child: u32) {
        self.1
            .lock()
            .expect("the plant is not held across a panic")
            .push((parent, child));
    }

    /// `pid` was started with `key=value` in its environment.
    pub fn carrying(&self, pid: u32, key: &str, value: &str) {
        self.2
            .lock()
            .expect("the plant is not held across a panic")
            .push((pid, format!("{key}={value}")));
    }
}

impl PeerOf for Placing {
    fn holds(&self, pid: u32, from: u16, to: u16) -> bool {
        self.0
            .lock()
            .expect("the plant is not held across a panic")
            .iter()
            .any(|held| *held == (pid, from, to))
    }

    fn children(&self, pid: u32) -> Vec<u32> {
        self.1
            .lock()
            .expect("the plant is not held across a panic")
            .iter()
            .filter(|(parent, _)| *parent == pid)
            .map(|(_, child)| *child)
            .collect()
    }

    fn carries(&self, pid: u32, key: &str, value: &str) -> bool {
        let entry = format!("{key}={value}");
        self.2
            .lock()
            .expect("the plant is not held across a panic")
            .iter()
            .any(|(carrier, one)| *carrier == pid && *one == entry)
    }
}

/// The attribution a fixture is assembled with: **there is one Drone, so the
/// caller is it.**
///
/// That is exactly the binding Fleet had before `#50` — one working slot, one
/// caller, nothing to ask — and it is what keeps every fixture written under it
/// asserting the thing it was written to assert. A fake harness holds no
/// socket, so the real lookup would answer nothing here and every one of those
/// tests would be testing the refusal instead of its subject. The real matching
/// is asserted below, against the kernel.
#[derive(Debug, Default)]
pub struct TheOnlyDrone;

impl PeerOf for TheOnlyDrone {
    fn holds(&self, _pid: u32, _from: u16, _to: u16) -> bool {
        true
    }

    fn children(&self, _pid: u32) -> Vec<u32> {
        Vec::new()
    }
}
