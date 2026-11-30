//! Whether the page a Job shows comes from a server in a slot it does not hold. A dev server that
//! could not start on a taken port leaves that port answering for the slot that holds it, so the
//! window opens another Job's code and the Job reads the wrong page as its own (armada-a4ew).
//! **The window still opens**, as he chose: the Job is told which slot serves the page.

use std::path::{Path, PathBuf};

use adapter_traits::{AgentHarness, Delivery, Vcs, WorkProduct};

use crate::daemon::Fleet;

/// The port of an address on this Mac, `localhost`, `127.0.0.1` or `[::1]` with a port named.
/// `None` for any other address.
pub(crate) fn local_port(url: &str) -> Option<u16> {
    let rest = url.split_once("://")?.1;
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    let (host, port) = authority.rsplit_once(':')?;
    matches!(host, "localhost" | "127.0.0.1" | "[::1]").then_some(())?;
    port.parse().ok()
}

/// The slot under `root` that `cwd` runs in, as `slot-N`, where it is none of `held`. Paths are
/// compared as the disk names them, since `lsof` says `/private/var` where a root says `/var`.
pub(crate) fn served_elsewhere(root: &str, cwd: &Path, held: &[String]) -> Option<String> {
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let cwd = real(cwd);
    let slots = real(&Path::new(root).join(adapter_traits::SLOT_ROOT));
    let slot = cwd.strip_prefix(&slots).ok()?.components().next()?.as_os_str().to_string_lossy().into_owned();
    let ours = held.iter().map(|one| real(&PathBuf::from(one))).any(|one| cwd.starts_with(one));
    (!ours).then_some(slot)
}

impl<H, V, W> Fleet<H, V, W>
where
    H: AgentHarness + Send + Sync + 'static,
    H::Error: std::error::Error + Send + Sync + 'static,
    V: Vcs + Delivery + Send + Sync + 'static,
    V::Error: std::error::Error + Send + Sync + 'static,
    V::CommitError: std::error::Error + Send + Sync + 'static,
    W: WorkProduct + Send + Sync + 'static,
    W::Error: std::error::Error + Send + Sync + 'static,
{
    /// `show_window` on a local port: where the server answering there runs in a slot this Job does
    /// not hold, the Job is told so at the next look of the walk notice loop. A Job Fleet does not
    /// host, or a port nothing listens on, is told nothing.
    pub(crate) async fn window_port_checked(&self, id: &str, url: &str) {
        let Some(port) = local_port(url) else { return };
        let Ok((_, hosting)) = self.session_and_hosting(id).await else { return };
        let Ok(served) = self.served_named(Some(&ipc::ManifestId::carried(&hosting.manifest_id))) else { return };
        let held = self.process_directories(id, &served, &hosting);
        let root = served.root().to_string();
        let found = tokio::task::spawn_blocking(move || served_elsewhere(&root, &adapters::leasing::served_from(port)?, &held))
            .await
            .ok()
            .flatten();
        if let Some(slot) = found {
            self.walk_builds().owed(
                id,
                format!(
                    "Your window on {url} shows a page served from {slot}, which this Job does not hold: \
                     port {port} belongs to a server running there, so the person sees that slot's code, not \
                     yours. Start your own server from your slot on a free port, then call show_window again \
                     with its address."
                ),
                ipc::Notice::WalkFailed,
            );
        }
    }
}
