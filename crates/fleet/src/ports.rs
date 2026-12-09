//! A span of ports per checkout, claimed on first need. `docs/concepts/fleet.md`, *Ports*.
//!
//! **What this module owns, and what it hands off.** Sizing a claim from a
//! Manifest's declared ports, probing a candidate before it is handed out, and
//! resolving `${port.NAME}` in a Command string are all here. Persisting the
//! claim is `store::ports`'; rewriting a compose document's published ports is
//! the compose adapter's, out of scope — see the concept page's own *Compose*
//! section.
//!
//! **The wrong call is unspeakable rather than checked**, the pattern
//! `docs/practices/rust.md` names: [`PortClaimant`] is `store`'s enum, not two
//! nullable fields a caller here could set both or neither of, and
//! [`PortRange::of`] takes every one of its three numbers so a caller cannot
//! build a range with a granule of zero and a division by it later.
//!

use std::collections::BTreeMap;
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use config::Manifest;
use store::{PortClaim, PortClaimant};

internal! {
mod widening;
}

#[cfg(any(test, feature = "test-support"))]
pub use widening::spread as spread_for_tests;

/// The range a checkout's port span is claimed from, and the unit its width rounds
/// up to. `settings.port-range-base`, `settings.port-range-ceiling` and
/// `settings.port-block-granule` in `crates/config/settings.toml`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortRange {
    base: u16,
    ceiling: u16,
    granule: u16,
}

impl PortRange {
    /// Every field named at once. **No `Default` and no setter** — a range
    /// with a granule of zero would divide by it below, and a caller building
    /// one field at a time could stop before naming it.
    pub const fn of(base: u16, ceiling: u16, granule: u16) -> PortRange {
        PortRange {
            base,
            ceiling,
            granule,
        }
    }

    pub fn base(&self) -> u16 {
        self.base
    }

    pub fn ceiling(&self) -> u16 {
        self.ceiling
    }

    pub fn granule(&self) -> u16 {
        self.granule
    }
}

/// The platform's ephemeral port floor, minus one — `net.inet.ip.portrange.first`
/// via `sysctl` on macOS, `net.ipv4.ip_local_port_range` in `/proc` on Linux —
/// or [`FALLBACK_CEILING`] where the read fails.
///
/// **Never the value nobody measured.** `docs/concepts/fleet.md`, *The range*:
/// detection supplies the default and an explicit `settings.port-range-ceiling`
/// still wins, so this is only ever the composition root's fallback for that
/// setting, never read again once the daemon is up — `lifetime = "Daemon
/// start"` in `crates/config/settings.toml`.
pub fn detect_ceiling() -> u16 {
    platform_ceiling().unwrap_or(FALLBACK_CEILING)
}

/// One below Linux's ephemeral floor. **A constant that stores the answer, not
/// the rule** — see [`detect_ceiling`]'s own doc for why it is the fallback
/// and never the default.
const FALLBACK_CEILING: u16 = 32_767;

#[cfg(target_os = "macos")]
fn platform_ceiling() -> Option<u16> {
    // SAFETY: `sysctlbyname` writes at most `size_of::<libc::c_int>()` bytes
    // through `oldp`, and `len` is set to that size before the call and
    // passed by mutable reference, which is the contract that bounds the
    // write to the local's own size. `name` is a NUL-terminated C string built
    // from a literal, so no user input reaches this call. Nothing is read
    // afterwards but `first`, and only when the call reported success and a
    // full `c_int`'s worth of bytes.
    #[allow(unsafe_code)]
    unsafe {
        let name = c"net.inet.ip.portrange.first";
        let mut first: libc::c_int = 0;
        let mut len = std::mem::size_of::<libc::c_int>();
        let asked = libc::sysctlbyname(
            name.as_ptr(),
            (&mut first as *mut libc::c_int).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        );
        if asked == 0 && len == std::mem::size_of::<libc::c_int>() && first > 1 {
            Some((first - 1) as u16)
        } else {
            None
        }
    }
}

#[cfg(target_os = "linux")]
fn platform_ceiling() -> Option<u16> {
    let read = std::fs::read_to_string("/proc/sys/net/ipv4/ip_local_port_range").ok()?;
    let first = read.split_whitespace().next()?;
    let first: u32 = first.parse().ok()?;
    u16::try_from(first.checked_sub(1)?).ok()
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
fn platform_ceiling() -> Option<u16> {
    None
}

/// A claim's width, sized from how many ports a Manifest declares and rounded
/// up to the granule. **Zero stays zero** — a repository that declares no
/// `ports:` claims nothing, rather than everything else paying for a
/// granule's worth of ports it never names.
pub fn rounded_width(declared: usize, granule: u16) -> u16 {
    if declared == 0 || granule == 0 {
        return declared.min(u16::MAX as usize) as u16;
    }
    let declared = declared.min(u16::MAX as usize) as u16;
    let remainder = declared % granule;
    if remainder == 0 {
        declared
    } else {
        declared - remainder + granule
    }
}

/// Whether a span of `width` starting at `base` is entirely inside the range
/// and does not overlap any already-claimed span.
fn fits(range: PortRange, base: u16, width: u16, occupied: &[(u16, u16)]) -> bool {
    let Some(top) = base.checked_add(width - 1) else {
        return false;
    };
    if base < range.base() || top > range.ceiling() {
        return false;
    }
    !occupied
        .iter()
        .any(|&(other_base, other_width)| overlaps(base, width, other_base, other_width))
}

fn overlaps(base: u16, width: u16, other_base: u16, other_width: u16) -> bool {
    let end = base.saturating_add(width);
    let other_end = other_base.saturating_add(other_width);
    base < other_end && other_base < end
}

/// Whether a port answers to a connect after this process could bind it.
///
/// **Load-bearing, not defensive.** `docs/concepts/fleet.md`, *Claiming*: a
/// bind can succeed under `SO_REUSEADDR` while something is still tearing
/// down, so the connect is what tells "nothing is here" from "something is
/// still finishing" — teardown that silently failed, teardown never declared,
/// and a process outside every tree are otherwise indistinguishable.
pub trait PortProbe {
    /// `true` where the port is free to hand out.
    fn free(&self, port: u16) -> bool;
}

/// The real probe: bind, then try to connect, on loopback.
pub struct BindConnectProbe;

impl PortProbe for BindConnectProbe {
    /// Free on **both loopbacks**: `localhost` reaches either, and a server held on `[::1]` alone
    /// read as free when only `127.0.0.1` was asked (armada-pyev, 5 Nov 2026).
    fn free(&self, port: u16) -> bool {
        free_on(std::net::Ipv4Addr::LOCALHOST.into(), port) && free_on(std::net::Ipv6Addr::LOCALHOST.into(), port)
    }
}

/// [`BindConnectProbe`] at one address. **A Mac with no IPv6 loopback is free there**: only a bind
/// refused as in use counts against `[::1]`.
fn free_on(ip: std::net::IpAddr, port: u16) -> bool {
    let addr = std::net::SocketAddr::new(ip, port);
    // **Connect first.** Binding before connecting would put this
    // process's own probe into LISTEN and then dial itself — the kernel
    // answers a socket in LISTEN whether or not anyone ever calls
    // `accept`, so that order finds every port "held" including the one
    // it just opened. Asking first is what makes the second check mean
    // anything.
    if TcpStream::connect_timeout(&addr, Duration::from_millis(50)).is_ok() {
        return false;
    }
    // Nothing answered — but a bind can still succeed under
    // `SO_REUSEADDR` while something is finishing teardown, so the port
    // is not handed out on the connect's silence alone. Binding and
    // dropping immediately is what confirms it, load-bearing rather than
    // defensive: teardown that silently failed, teardown never declared,
    // and a process outside every tree are otherwise indistinguishable.
    match TcpListener::bind(addr) {
        Ok(_) => true,
        Err(why) => ip.is_ipv6() && why.kind() != std::io::ErrorKind::AddrInUse,
    }
}

/// The first span of `width` in `range`, stepping by the granule, every port
/// in it probed free. `None` where nothing in the range fits.
pub fn pick_span<P: PortProbe>(
    range: PortRange,
    width: u16,
    occupied: &[(u16, u16)],
    probe: &P,
) -> Option<u16> {
    if width == 0 {
        return None;
    }
    let mut base = range.base();
    loop {
        if base.checked_add(width - 1).map(|top| top > range.ceiling()) != Some(false) {
            return None;
        }
        if fits(range, base, width, occupied)
            && (base..=base.saturating_add(width - 1)).all(|port| probe.free(port))
        {
            return Some(base);
        }
        base = match base.checked_add(range.granule().max(1)) {
            Some(next) => next,
            None => return None,
        };
    }
}

/// `ARMADA_PORT_<NAME>` — the name uppercased, and anything that is not
/// `[A-Z0-9_]` after uppercasing turned into `_`. **Every declared port name
/// gets one of these, `env` or not**, per `docs/concepts/manifest.md`, *Ports*:
/// "`env` exists because a command string covers one channel and there are
/// more" — this is the guaranteed form.
pub fn armada_port_env_name(name: &str) -> String {
    let mut out = String::from("ARMADA_PORT_");
    for ch in name.chars() {
        let upper = ch.to_ascii_uppercase();
        if upper.is_ascii_alphanumeric() || upper == '_' {
            out.push(upper);
        } else {
            out.push('_');
        }
    }
    out
}

/// Replace every `${port.NAME}` in `text` with the number `ports` holds for
/// `NAME`. **Plain substitution, not shell expansion** —
/// `checks_runner::run`'s own header rules that out for a Command string, and
/// this is the same rule one layer up: the replacement happens before the
/// string ever reaches a splitter that does not interpret `$`.
///
/// A `${port.NAME}` naming a port `ports` does not hold is left exactly as
/// written — the Manifest declares its own `ports:`, so an unresolved
/// reference is a typo to be read off the rendered command, not a value this
/// function has anything else to offer.
pub fn resolve_ports(text: &str, ports: &BTreeMap<String, u16>) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find("${port.") {
        out.push_str(&rest[..start]);
        let after = &rest[start + "${port.".len()..];
        match after.find('}') {
            Some(end) => {
                let name = &after[..end];
                match ports.get(name) {
                    Some(port) => out.push_str(&port.to_string()),
                    None => out.push_str(&rest[start..start + "${port.".len() + end + 1]),
                }
                rest = &after[end + 1..];
            }
            None => {
                out.push_str(&rest[start..]);
                rest = "";
                break;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Why a claim could not be made.
#[derive(Debug)]
pub enum PortsRefused {
    /// Two ports in one Manifest declare the same `env`. Refused at claim
    /// time rather than at load, per `docs/concepts/manifest.md`, *Ports*: the
    /// check is a whole Manifest set, and a config-load check scoped to
    /// one file cannot see across the set that matters.
    CollidingEnv { name: String },
    /// Every candidate span in the range was either occupied or failed the
    /// probe. **Never guessed past** — `docs/concepts/fleet.md`'s "never guess
    /// high" is the ceiling's rule and this is its consequence at claim time:
    /// a range with nothing left in it refuses rather than handing out a span
    /// the kernel might also assign.
    RangeExhausted { width: u16 },
    /// A port a person pinned a server to is held by something else. `holder` says what where
    /// Fleet knows: a server of its own on some checkout, and none for a program it did not start.
    PinnedTaken { name: String, port: u16, holder: Option<String> },
    /// The store would not say what is occupied. Nothing was spawned.
    Database(store::ReadError),
    /// The claim itself would not write. Nothing was spawned.
    Write(store::WriteError),
}

impl std::fmt::Display for PortsRefused {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PortsRefused::CollidingEnv { name } => {
                write!(out, "two declared ports both name `env: {name}`")
            }
            PortsRefused::RangeExhausted { width } => {
                write!(out, "no span of {width} free ports was left in the range")
            }
            PortsRefused::PinnedTaken { name, port, holder } => write!(
                out,
                "`{name}` is pinned to port {port}, which {} holds",
                holder.as_deref().unwrap_or("a program Armada did not start")
            ),
            PortsRefused::Database(cause) => {
                write!(out, "what is already claimed could not be read: {cause}")
            }
            PortsRefused::Write(cause) => write!(out, "the claim would not write: {cause}"),
        }
    }
}

impl std::error::Error for PortsRefused {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PortsRefused::Database(cause) => Some(cause),
            PortsRefused::Write(cause) => Some(cause),
            PortsRefused::CollidingEnv { .. }
            | PortsRefused::RangeExhausted { .. }
            | PortsRefused::PinnedTaken { .. } => None,
        }
    }
}

/// The declared ports of one Manifest, each named and given an
/// `ARMADA_PORT_<NAME>` plus its own `env` where it declares one. `None` where
/// two ports collide on the same `env`.
///
/// **Names, not numbers.** What a claim resolves those names to is a later
/// question — this only says which variable names a claim, once made, has to
/// fill in.
pub fn env_names(manifest: &Manifest) -> Result<BTreeMap<String, Vec<String>>, PortsRefused> {
    let mut seen = BTreeMap::new();
    let mut names: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for port_name in manifest.port_names() {
        let declared = manifest.port(&port_name).expect("just listed");
        let mut vars = vec![armada_port_env_name(&port_name)];
        if let Some(env) = declared.env() {
            if let Some(earlier) = seen.insert(env.to_string(), port_name.clone()) {
                let _ = earlier;
                return Err(PortsRefused::CollidingEnv {
                    name: env.to_string(),
                });
            }
            vars.push(env.to_string());
        }
        names.insert(port_name, vars);
    }
    Ok(names)
}

/// Every variable a claimed span sets, resolved to the numbers `ports` maps
/// each declared name to.
pub fn env_vars(
    names: &BTreeMap<String, Vec<String>>,
    ports: &BTreeMap<String, u16>,
) -> Vec<(String, String)> {
    let mut vars = Vec::new();
    for (name, keys) in names {
        let Some(port) = ports.get(name) else {
            continue;
        };
        for key in keys {
            vars.push((key.clone(), port.to_string()));
        }
    }
    vars
}

/// The claimed span, read back as a name-to-port map — what
/// [`resolve_ports`] and [`env_vars`] both need and neither can build on its
/// own, since a claim carries only a base and a width and the names come from
/// the Manifest, in the order it declares them.
pub fn port_map(manifest: &Manifest, claim: &PortClaim) -> BTreeMap<String, u16> {
    manifest
        .port_names()
        .into_iter()
        .enumerate()
        .filter(|(offset, _)| (*offset as u32) < u32::from(claim.width))
        .map(|(offset, name)| (name, claim.base + offset as u16))
        .collect()
}

use crate::daemon::Fleet;

impl Fleet {

    /// Claim a span for `claimant`, sized from the Manifest's `ports:` and
    /// rounded to the granule. **The one place a span is picked**, so two
    /// checkouts' spans never overlap: it reads [`Store::every_port_claim`]
    /// before probing a candidate.
    ///
    /// [`Store::every_port_claim`]: store::Store::every_port_claim
    pub async fn try_claim(
        &self,
        claimant: PortClaimant,
        manifest: &Manifest,
    ) -> Result<(), PortsRefused> {
        let declared = manifest.port_names();
        if declared.is_empty() {
            return Ok(());
        }
        env_names(manifest)?;
        let width = rounded_width(declared.len(), self.port_range().granule());
        let occupied: Vec<(u16, u16)> = self
            .store()
            .lock()
            .await
            .every_port_claim()
            .map_err(PortsRefused::Database)?
            .iter()
            .map(|claim| (claim.base, claim.width))
            .collect();
        let Some(base) = pick_span(self.port_range(), width, &occupied, &BindConnectProbe) else {
            return Err(PortsRefused::RangeExhausted { width });
        };
        self.store()
            .lock()
            .await
            .claim_port_span(&PortClaim {
                claimant,
                base,
                width,
                claimed_at: self.now(),
            })
            .map_err(PortsRefused::Write)?;
        Ok(())
    }

    /// The main checkout's own claimed span, resolved to a name-to-port map.
    /// The checkout at the repository's root — [`checkout_ports`] is the
    /// general shape, and what a server started on another checkout uses.
    ///
    /// [`checkout_ports`]: Fleet::checkout_ports
    pub async fn main_checkout_ports(
        &self,
        served: &crate::repositories::Served,
    ) -> BTreeMap<String, u16> {
        self.checkout_ports(served, served.root()).await
    }

    /// One checkout's own claimed span, resolved to a name-to-port map.
    /// **Claimed on first need, and reused after that** — the proof run after
    /// a merge draws from this, and so does a server started on a checkout.
    ///
    /// **A span per checkout and not per repository.** Two checkouts of one
    /// repository each declare its `ports:`, and one span between them is the
    /// number two servers bind — `#1577`. Whether `path` is a checkout of this
    /// repository is settled before here, in `crate::checkouts`.
    pub async fn checkout_ports(
        &self,
        served: &crate::repositories::Served,
        path: &str,
    ) -> BTreeMap<String, u16> {
        if let Some(claim) = self.checkout_claim(path).await {
            return port_map(served.manifest(), &claim);
        }
        // First need: nothing to escalate and nobody to tell if this
        // refuses, for `checkout_port_env`'s own reason — a proof run
        // with an unresolved `${port.NAME}` is diagnosable from its own log,
        // and there is nobody here to carry a `not_configurable`.
        let _ = self
            .try_claim(PortClaimant::Checkout(path.to_string()), served.manifest())
            .await;
        match self.checkout_claim(path).await {
            Some(claim) => port_map(served.manifest(), &claim),
            None => BTreeMap::new(),
        }
    }

    /// Every variable the main checkout's claimed span sets:
    /// `ARMADA_PORT_<NAME>` and any declared `env`, for the proof run after a
    /// merge and for a server started on it.
    pub async fn main_checkout_port_env(
        &self,
        served: &crate::repositories::Served,
    ) -> Vec<(String, String)> {
        self.checkout_port_env(served, served.root()).await
    }

    /// Every variable one checkout's claimed span sets.
    pub async fn checkout_port_env(
        &self,
        served: &crate::repositories::Served,
        path: &str,
    ) -> Vec<(String, String)> {
        let names = match env_names(served.manifest()) {
            Ok(names) => names,
            Err(_) => return Vec::new(),
        };
        let ports = self.checkout_ports(served, path).await;
        env_vars(&names, &ports)
    }

    async fn checkout_claim(&self, path: &str) -> Option<PortClaim> {
        self.store()
            .lock()
            .await
            .port_span_for_checkout(path)
            .ok()
            .flatten()
    }

    /// Release every checkout's span, the main one's and any worktree's a
    /// server was held on. **Called once, at Fleet shutdown** —
    /// `docs/concepts/fleet.md`, *Servers*: a checkout's span is held for as
    /// long as Fleet runs rather than per run, so nothing releases it between
    /// one proof run and the next. **A checkout with a server up keeps its
    /// span**: the server outlives Fleet, and the next one holds its ports.
    ///
    /// **`pub`, and not `pub`**: the composition root calls this
    /// directly once the turn loop has drained. See `armada::serve`.
    pub async fn released_checkout_ports(&self) {
        for claim in self.checkout_claims().await {
            if self.checkout_has_a_server_up(&claim) {
                continue;
            }
            let _ = self.store().lock().await.release_port_span(&claim.claimant);
        }
    }

    /// Whether the checkout `claim` is for has a server up, which is what keeps its span.
    fn checkout_has_a_server_up(&self, claim: &PortClaim) -> bool {
        match &claim.claimant {
            PortClaimant::Checkout(path) => {
                self.servers().any_live(&crate::servers::Holder::Checkout(path.clone()))
            }
            _ => false,
        }
    }

    /// Every checkout claim, one per checkout path.
    async fn checkout_claims(&self) -> Vec<PortClaim> {
        let every = self.store().lock().await.every_port_claim();
        let every = every.unwrap_or_default().into_iter();
        every
            .filter(|claim| matches!(claim.claimant, PortClaimant::Checkout(_)))
            .collect()
    }

    /// At boot, confirm each checkout claim a crashed Fleet left behind is
    /// still good before this process reuses it. **The bind-and-connect
    /// probe rule applies here exactly as it does to a fresh claim** — a row
    /// on disk says nothing about whether the ports it names are still free,
    /// only that the last Fleet to hold them believed they were. A span that
    /// fails the probe is released rather than reused, so the next call to
    /// [`checkout_ports`](Fleet::checkout_ports) claims a fresh one.
    pub async fn reconciled_checkout_ports(&self) {
        for claim in self.checkout_claims().await {
            // The ports are bound by the server a Fleet before this one left up, which is
            // adopted by now: the claim is the one it is on.
            if self.checkout_has_a_server_up(&claim) {
                continue;
            }
            let top = claim.base.saturating_add(claim.width.saturating_sub(1));
            if !(claim.base..=top).all(|port| BindConnectProbe.free(port)) {
                let _ = self.store().lock().await.release_port_span(&claim.claimant);
            }
        }
    }
}
