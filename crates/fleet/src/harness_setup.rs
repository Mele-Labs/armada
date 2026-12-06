//! Codex installed and signed in on Bridge's press. `docs/practices/protocol/a-harness-installed-and-signed-in.md`.
//!
//! **What runs is the adapter's**: the installer it finds, the account's sign-in and its status, the
//! proxy's `--config` values and its model list. Fleet holds where each stands, runs one at a time,
//! and moves what the next Codex Job starts with. **In memory**: a restarted Fleet reads the proxy
//! from the Keychain and the account from `codex login status` again.

use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use adapter_traits::Secret;
use adapters::{CodexInstaller, CodexProxy, HostedHarness};
use api::Refusal;
use ipc::{Event, HarnessSetup, HarnessSetups, HarnessSignedIn, SignInHarness, WireError};

use crate::daemon::Fleet;

/// What each signed-in harness has used, for the title bar's rings.
mod usage;

/// A harness Fleet does not install or sign in. A 422.
const HARNESS_UNKNOWN: &str = "fleet.harness_unknown";
/// Nothing on this Mac installs it. A 422.
const HARNESS_NOT_INSTALLABLE: &str = "fleet.harness_not_installable";
/// Signed in before it is installed. A 422.
const HARNESS_NOT_INSTALLED: &str = "fleet.harness_not_installed";
/// A proxy whose address is not a URL, or whose key is blank. A 422.
const HARNESS_PROXY_UNACCEPTABLE: &str = "fleet.harness_proxy_unacceptable";

/// The longest an install or the account's sign-in may run, so one stuck on the network or on a page
/// he closed does not leave every later press starting nothing.
const RUN_WITHIN: Duration = Duration::from_secs(10 * 60);
/// The longest the proxy may take to list its models.
const PROXY_WITHIN: Duration = Duration::from_secs(20);

/// Where the proxy's address and key are kept. **A seam so a test keeps them in memory**: the
/// composition root hands in the Keychain's.
pub trait ProxyKeys: Send + Sync + 'static {
    fn keep(&self, proxy: &CodexProxy, key: Secret<String>) -> Result<(), String>;
    fn key(&self) -> Result<Option<Secret<String>>, String>;
    fn forget(&self) -> Result<(), String>;
}

impl ProxyKeys for adapters::CodexProxyKeys {
    fn keep(&self, proxy: &CodexProxy, key: Secret<String>) -> Result<(), String> {
        adapters::CodexProxyKeys::keep(self, proxy, key)
    }
    fn key(&self) -> Result<Option<Secret<String>>, String> {
        adapters::CodexProxyKeys::key(self)
    }
    fn forget(&self) -> Result<(), String> {
        adapters::CodexProxyKeys::forget(self)
    }
}

/// Where the installer and the sign-in run: the person's home, on the `PATH` a Job is given, and
/// where Homebrew is looked for. A test plants its own.
#[derive(Clone, Debug)]
pub struct SetupRun {
    pub home: String,
    pub path: String,
    pub brew_places: Vec<String>,
}

impl SetupRun {
    pub fn of(host: &crate::daemon::Host) -> SetupRun {
        SetupRun {
            home: host.home.clone(),
            path: host.path.clone(),
            brew_places: adapters::BREW_PLACES.iter().map(|at| at.to_string()).collect(),
        }
    }

    fn installer(&self) -> Option<CodexInstaller> {
        let places: Vec<&str> = self.brew_places.iter().map(String::as_str).collect();
        CodexInstaller::found_in(&self.path, &places)
    }

    /// `Err` of why `program` did not exit 0. Its input is held open until it ends, as the agents'
    /// sign-in holds it; its output is read and dropped.
    async fn ran(&self, program: &str, args: &[String]) -> Result<(), String> {
        let mut child = tokio::process::Command::new(program)
            .args(args)
            .current_dir(&self.home)
            .env("HOME", &self.home)
            .env("PATH", &self.path)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|why| format!("`{program}` did not start: {why}"))?;
        let held = child.stdin.take();
        let ended = tokio::time::timeout(RUN_WITHIN, child.wait_with_output()).await;
        drop(held);
        let output = ended
            .map_err(|_| format!("`{program}` was ended after {} minutes.", RUN_WITHIN.as_secs() / 60))?
            .map_err(|why| format!("`{program}` could not be waited on: {why}"))?;
        match output.status.success() {
            true => Ok(()),
            false => {
                let said = String::from_utf8_lossy(&output.stderr);
                let last = said.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or_default().trim();
                Err(format!("`{program}` ended {}: {last}", output.status))
            }
        }
    }
}

/// Where Codex's install and sign-in stand, and the proxy's models. `std` locks, never held across
/// an `.await`.
pub struct HarnessHeld {
    state: Mutex<HarnessSetup>,
    run: Mutex<SetupRun>,
    keys: OnceLock<Arc<dyn ProxyKeys>>,
    proxy_models: Mutex<Option<Vec<String>>>,
    /// When the proxy's spend was last asked: `usage::SPEND_EVERY`.
    spend_asked: Mutex<Option<std::time::Instant>>,
}

impl HarnessHeld {
    /// Signed in through `proxy` where the start read one from the Keychain.
    pub fn running(run: SetupRun, proxy: Option<&CodexProxy>) -> HarnessHeld {
        let state = HarnessSetup {
            harness: HostedHarness::Codex.name().to_string(),
            signed_in: proxy.map(|_| HarnessSignedIn::Proxy),
            proxy_url: proxy.map(|proxy| proxy.url().to_string()),
            account: adapters::CODEX_ACCOUNT_NAME.to_string(),
            proxy: adapters::CODEX_PROXY_NAME.to_string(),
            ..Default::default()
        };
        HarnessHeld {
            state: Mutex::new(state),
            run: Mutex::new(run),
            keys: OnceLock::new(),
            proxy_models: Mutex::default(),
            spend_asked: Mutex::default(),
        }
    }

    /// Where a test plants a run of its own, in place of this Mac's.
    #[cfg(any(test, feature = "test-support"))]
    pub fn plant(&self, run: SetupRun) {
        *self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = run;
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HarnessSetup> {
        self.state.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn run(&self) -> SetupRun {
        self.run.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clone()
    }

    fn models(&self) -> std::sync::MutexGuard<'_, Option<Vec<String>>> {
        self.proxy_models.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The proxy's models, where Codex is signed in through one and it listed some.
    pub fn proxy_models(&self) -> Option<Vec<String>> {
        self.models().clone().filter(|models| !models.is_empty())
    }

    /// The proxy Codex is signed in through, if it is: what a review or a Judge press on Codex asks through.
    pub fn proxy(&self) -> Option<CodexProxy> {
        let held = self.held();
        match held.signed_in {
            Some(HarnessSignedIn::Proxy) => held.proxy_url.as_deref().and_then(|url| CodexProxy::at(url).ok()),
            _ => None,
        }
    }
}

impl Fleet {
    /// Where the proxy's key is kept, handed in by the composition root once Fleet is built.
    pub fn keeping_proxy_keys_with(&self, keys: Arc<dyn ProxyKeys>) {
        let _ = self.harness_setup().keys.set(keys);
    }

    /// `get_harness_setup`.
    pub fn harness_setups_now(&self) -> HarnessSetups {
        HarnessSetups { harnesses: vec![self.harness_setup_now()] }
    }

    /// Codex's row: what is held, with whether it is installed and what would install it read now.
    fn harness_setup_now(&self) -> HarnessSetup {
        self.codex_probed();
        let held = self.harness_setup().held().clone();
        let installed = self.hosts().processes().installed(HostedHarness::Codex);
        let installer = match installed {
            true => None,
            false => self.harness_setup().run().installer().map(|found| found.name().to_string()),
        };
        HarnessSetup { installed, installer, ..held }
    }

    /// Codex installed outside Armada since Fleet started: looked for on the `PATH` a Job is given,
    /// by the lookup an install ends with, for as long as it is not known. Found, it is a Job's to name.
    pub(crate) fn codex_probed(&self) {
        let processes = self.hosts().processes();
        if processes.codex_path().is_some() {
            return;
        }
        if let Some(at) = adapters::codex_on(&self.harness_setup().run().path) {
            processes.codex_installed_at(at);
        }
    }

    /// The row moved by `change`, said on the stream, and answered.
    fn harness_setup_moved(&self, change: impl FnOnce(&mut HarnessSetup)) -> HarnessSetup {
        change(&mut self.harness_setup().held());
        let now = self.harness_setup_now();
        self.publish(Event::HarnessSetupChanged(now.clone()));
        self.harness_rows_moved();
        now
    }

    fn harness_refused(&self, code: &'static str, why: String) -> Refusal {
        Refusal::Unacceptable(WireError::raised(code, why, self.run_id()))
    }

    fn harness_named(&self, name: &str) -> Result<(), Refusal> {
        match HostedHarness::named(name) {
            Some(HostedHarness::Codex) => Ok(()),
            _ => Err(self.harness_refused(
                HARNESS_UNKNOWN,
                format!("Fleet installs and signs in {} and no other harness; this asked for {name:?}.", HostedHarness::Codex.name()),
            )),
        }
    }

    /// The models settings serve changed, so Bridge reads `list_models` again.
    fn models_moved(&self) {
        self.publish(Event::SettingsChanged(self.machine_settings().listed()));
    }

    /// `install_harness`: the first installer this Mac has, run in the background. A press while one
    /// runs, or once it is installed, runs nothing and answers the state.
    pub fn harness_install_pressed(self: &Arc<Self>, harness: &str) -> Result<HarnessSetup, Refusal> {
        self.harness_named(harness)?;
        let now = self.harness_setup_now();
        if now.installed || now.installing {
            return Ok(now);
        }
        let run = self.harness_setup().run();
        let Some(installer) = run.installer() else {
            return Err(self.harness_refused(HARNESS_NOT_INSTALLABLE, adapters::no_codex_installer()));
        };
        let now = self.harness_setup_moved(|held| {
            held.installing = true;
            held.why = None;
        });
        let fleet = Arc::clone(self);
        tokio::spawn(async move {
            let (program, args) = installer.command();
            let installed = run.ran(&program, &args).await.and_then(|()| {
                adapters::codex_on(&run.path).ok_or_else(|| {
                    format!("{} finished, but Codex is not on the PATH a Job is given: {}", installer.name(), run.path)
                })
            });
            if let Ok(at) = &installed {
                fleet.hosts().processes().codex_installed_at(at.clone());
            }
            fleet.harness_setup_moved(|held| {
                held.installing = false;
                held.why = installed.as_ref().err().cloned();
            });
            if installed.is_ok() {
                fleet.codex_models_asked().await;
                fleet.models_moved();
                fleet.harness_sign_in_read().await;
            }
        });
        Ok(now)
    }

    /// `sign_in_harness`: the account in the browser, or the proxy where the body names one. A press
    /// while one runs starts nothing and answers the state.
    pub fn harness_sign_in_pressed(self: &Arc<Self>, sign_in: SignInHarness) -> Result<HarnessSetup, Refusal> {
        self.harness_named(&sign_in.harness)?;
        let now = self.harness_setup_now();
        if !now.installed {
            return Err(self.harness_refused(
                HARNESS_NOT_INSTALLED,
                format!("{} is not installed on this Mac. Install it first.", HostedHarness::Codex.name()),
            ));
        }
        let proxied = match sign_in.proxy {
            None => None,
            Some(asked) => {
                let proxy = CodexProxy::at(&asked.url).map_err(|why| self.harness_refused(HARNESS_PROXY_UNACCEPTABLE, why))?;
                if asked.key.trim().is_empty() {
                    return Err(self.harness_refused(HARNESS_PROXY_UNACCEPTABLE, format!("{}'s key is blank.", adapters::CODEX_PROXY_NAME)));
                }
                let Some(keys) = self.harness_setup().keys.get().cloned() else {
                    return Err(self.harness_refused(HARNESS_PROXY_UNACCEPTABLE, String::from("Nothing on this Fleet can keep a key.")));
                };
                Some((proxy, Secret::new(asked.key.trim().to_string()), keys))
            }
        };
        if now.signing_in {
            return Ok(now);
        }
        let now = self.harness_setup_moved(|held| {
            held.signing_in = true;
            held.why = None;
        });
        let fleet = Arc::clone(self);
        match proxied {
            Some((proxy, key, keys)) => tokio::spawn(async move { fleet.signed_in_through(proxy, key, keys).await }),
            None => tokio::spawn(async move { fleet.signed_in_to_the_account().await }),
        };
        Ok(now)
    }

    /// The proxy's model list asked with `key`, and only an answer keeps either.
    async fn signed_in_through(&self, proxy: CodexProxy, key: Secret<String>, keys: Arc<dyn ProxyKeys>) {
        let asked = proxy.clone();
        let kept = tokio::task::spawn_blocking(move || {
            let models = adapters::ask_proxy_models(&asked, &key, PROXY_WITHIN)?;
            keys.keep(&asked, key)?;
            Ok::<_, String>(models)
        })
        .await
        .unwrap_or_else(|_| Err(String::from("The sign-in was cut short.")));
        match kept {
            Ok(models) => {
                self.hosts().processes().codex_through(Some(proxy.clone()));
                *self.harness_setup().models() = Some(models);
                self.harness_setup_moved(|held| {
                    held.signing_in = false;
                    held.signed_in = Some(HarnessSignedIn::Proxy);
                    held.proxy_url = Some(proxy.url().to_string());
                });
                self.models_moved();
                self.proxy_spend_read(true).await;
            }
            Err(why) => {
                self.harness_setup_moved(|held| {
                    held.signing_in = false;
                    held.why = Some(why);
                });
            }
        }
    }

    /// `codex login` run to its end, then asked whether it took. A proxy kept before is forgotten,
    /// so the next Job runs on the account.
    async fn signed_in_to_the_account(&self) {
        let run = self.harness_setup().run();
        let signed_in = match self.hosts().processes().codex_path() {
            None => Err(format!("{} is not installed on this Mac.", HostedHarness::Codex.name())),
            Some(codex) => {
                let args: Vec<String> = adapters::codex_sign_in_args().iter().map(|one| one.to_string()).collect();
                match run.ran(&codex, &args).await {
                    Ok(()) if account_signed_in(&run, &codex).await => Ok(()),
                    Ok(()) => Err(format!("The sign-in ended, but {} says it is not signed in.", HostedHarness::Codex.name())),
                    Err(why) => Err(why),
                }
            }
        };
        // Signed in, but a proxy's key left in the Keychain is said on the row, not dropped.
        let mut unforgotten = None;
        let took = signed_in.is_ok();
        if took {
            self.hosts().processes().codex_through(None);
            let was_proxied = self.harness_setup().models().take().is_some();
            if let Some(keys) = self.harness_setup().keys.get().cloned() {
                if let Err(why) = tokio::task::spawn_blocking(move || keys.forget()).await.unwrap_or(Ok(())) {
                    unforgotten = Some(format!("{}'s key is still in the Keychain: {why}", adapters::CODEX_PROXY_NAME));
                }
            }
            // The account's models are the ones listed now, whether or not a proxy's were held.
            if self.codex_models_asked().await || was_proxied {
                self.models_moved();
            }
        }
        self.harness_setup_moved(|held| {
            held.signing_in = false;
            match signed_in {
                Ok(()) => {
                    held.signed_in = Some(HarnessSignedIn::Account);
                    held.proxy_url = None;
                    held.why = unforgotten;
                }
                Err(why) => held.why = Some(why),
            }
        });
        if took {
            self.codex_windows_read().await;
        }
    }

    /// Read once Fleet is serving, and after an install: the proxy's models where it signs in through
    /// one, else whether the account is signed in. Said on the stream where it moved.
    pub async fn harness_sign_in_read(&self) {
        self.harness_rows_moved();
        let Some(codex) = self.hosts().processes().codex_path() else { return };
        let through_proxy = self.harness_setup().held().signed_in == Some(HarnessSignedIn::Proxy);
        if through_proxy {
            let (Some(keys), Some(url)) = (self.harness_setup().keys.get().cloned(), self.harness_setup().held().proxy_url.clone())
            else {
                return;
            };
            let read = tokio::task::spawn_blocking(move || {
                let proxy = CodexProxy::at(&url)?;
                let key = keys.key()?.ok_or_else(|| format!("{}'s key is not in the Keychain.", adapters::CODEX_PROXY_NAME))?;
                adapters::ask_proxy_models(&proxy, &key, PROXY_WITHIN)
            })
            .await
            .unwrap_or_else(|_| Err(String::from("The read was cut short.")));
            match read {
                Ok(models) => {
                    *self.harness_setup().models() = Some(models);
                    self.models_moved();
                    self.proxy_spend_read(true).await;
                }
                Err(why) => {
                    self.harness_setup_moved(|held| held.why = Some(why));
                }
            }
            return;
        }
        let signed_in = account_signed_in(&self.harness_setup().run(), &codex).await;
        if signed_in != (self.harness_setup().held().signed_in == Some(HarnessSignedIn::Account)) {
            self.harness_setup_moved(|held| held.signed_in = signed_in.then_some(HarnessSignedIn::Account));
        }
    }
}

/// `codex login status` exited 0.
async fn account_signed_in(run: &SetupRun, codex: &str) -> bool {
    let args: Vec<String> = adapters::codex_signed_in_args().iter().map(|one| one.to_string()).collect();
    run.ran(codex, &args).await.is_ok()
}
