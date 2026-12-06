//! Codex installed and signed in on Bridge's press: the first installer found is run and Codex is
//! a Job's to name once it is on the `PATH`; the account's sign-in is run and asked whether it took;
//! a proxy's key is kept only once its model list answers, and the models served are the proxy's.
//! **Stand-in programs and a stand-in proxy on this machine**: nothing installs, opens a browser or
//! touches the Keychain.

use std::io::{Read, Write};
use std::net::TcpListener;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{Arc, Mutex};

use adapter_traits::Secret;
use adapters::{CodexProxy, CodexReading, HostedHarness};
use api::{Refusal, Settings};
use ipc::{HarnessProxy, HarnessSetup, HarnessSignedIn, InstallHarness, PlanWindow, RingBand, SignInHarness};

use fleet::harness_setup::{ProxyKeys, SetupRun};
use fleet::test_support::tmp::TempDir;
use fleet_support::session_host::{eventually, rig, Rig};

const KEY: &str = "sk-proxy-s3cret";

/// The proxy's address and key, in memory.
#[derive(Default)]
struct Kept(Mutex<Option<(String, String)>>);

impl ProxyKeys for Kept {
    fn keep(&self, proxy: &CodexProxy, key: Secret<String>) -> Result<(), String> {
        *self.0.lock().unwrap() = Some((proxy.url().to_string(), key.expose().clone()));
        Ok(())
    }
    fn key(&self) -> Result<Option<Secret<String>>, String> {
        Ok(self.0.lock().unwrap().as_ref().map(|(_, key)| Secret::new(key.clone())))
    }
    fn forget(&self) -> Result<(), String> {
        *self.0.lock().unwrap() = None;
        Ok(())
    }
}

fn script(at: &Path, body: &str) -> String {
    std::fs::write(at, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(at, std::fs::Permissions::from_mode(0o755)).unwrap();
    at.to_string_lossy().to_string()
}

/// A run in `home`, on `home/bin` alone, with no Homebrew outside it.
fn planted(rig: &Rig, home: &TempDir) -> String {
    let bin = home.path().join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    rig.fleet.harness_setup().plant(SetupRun {
        home: home.path().to_string_lossy().to_string(),
        path: bin.to_string_lossy().to_string(),
        brew_places: Vec::new(),
    });
    bin.to_string_lossy().to_string()
}

fn codex() -> String {
    HostedHarness::Codex.name().to_string()
}

fn now(rig: &Rig) -> HarnessSetup {
    rig.fleet.harness_setups_now().harnesses.into_iter().next().expect("Codex's row")
}

fn code_of(refused: Refusal) -> String {
    match refused {
        Refusal::Unacceptable(error) => error.code.to_string(),
        other => panic!("refused as unacceptable, not {other:?}"),
    }
}

/// A proxy that answers one request with `status` and `body`, and the request as it came.
fn proxy(status: &'static str, body: &'static str) -> (String, std::thread::JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", listener.local_addr().unwrap());
    let served = std::thread::spawn(move || {
        let (mut stream, _) = listener.accept().unwrap();
        let mut request = Vec::new();
        let mut chunk = [0u8; 4096];
        while !String::from_utf8_lossy(&request).contains("\r\n\r\n") {
            let n = stream.read(&mut chunk).unwrap();
            if n == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..n]);
        }
        let answer = format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(answer.as_bytes()).unwrap();
        String::from_utf8_lossy(&request).to_string()
    });
    (url, served)
}

#[tokio::test]
async fn an_install_runs_the_first_installer_and_codex_is_a_jobs_to_name_after() {
    let rig = rig();
    let home = TempDir::new();
    let bin = planted(&rig, &home);
    let said = home.path().join("brew-was-told");
    // Homebrew, standing in: it says what it was told and puts a Codex on the PATH that is signed in.
    script(
        &Path::new(&bin).join("brew"),
        &format!(
            "echo \"$@\" > '{}'\nprintf '#!/bin/sh\\nexit 0\\n' > '{bin}/codex'\n/bin/chmod +x '{bin}/codex'",
            said.display()
        ),
    );
    assert_eq!(now(&rig).installer.as_deref(), Some("Homebrew"));
    assert!(!now(&rig).installed);

    let answered = Arc::clone(&rig.fleet).install_harness(InstallHarness { harness: codex() }).await.expect("pressed");
    assert!(answered.installing);

    eventually(|| async { now(&rig).installed && !now(&rig).installing }).await;
    assert_eq!(std::fs::read_to_string(&said).unwrap().trim(), "install --cask codex");
    assert_eq!(rig.stand_in.codex.lock().unwrap().as_deref(), Some(format!("{bin}/codex").as_str()));
    assert_eq!(now(&rig).why, None);
    // `codex login status` exited 0, so the account reads as signed in.
    eventually(|| async { now(&rig).signed_in == Some(HarnessSignedIn::Account) }).await;
}

#[tokio::test]
async fn a_mac_with_no_installer_and_a_harness_fleet_does_not_install_are_refused() {
    let rig = rig();
    let home = TempDir::new();
    planted(&rig, &home);
    assert_eq!(now(&rig).installer, None);

    let refused = Arc::clone(&rig.fleet).install_harness(InstallHarness { harness: codex() }).await.expect_err("nothing installs it");
    assert_eq!(code_of(refused), "fleet.harness_not_installable");

    let refused = Arc::clone(&rig.fleet)
        .install_harness(InstallHarness { harness: HostedHarness::AgentCli.name().to_string() })
        .await
        .expect_err("not one Fleet installs");
    assert_eq!(code_of(refused), "fleet.harness_unknown");

    let refused = Arc::clone(&rig.fleet)
        .sign_in_harness(SignInHarness { harness: codex(), proxy: None })
        .await
        .expect_err("not installed");
    assert_eq!(code_of(refused), "fleet.harness_not_installed");
}

#[tokio::test]
async fn a_proxy_is_kept_once_its_models_answer_and_codex_jobs_run_through_it() {
    let rig = rig();
    let home = TempDir::new();
    let bin = planted(&rig, &home);
    rig.fleet.hosts().processes().codex_installed_at(script(&Path::new(&bin).join("codex"), "exit 0"));
    let kept = Arc::new(Kept::default());
    rig.fleet.keeping_proxy_keys_with(Arc::clone(&kept) as Arc<dyn ProxyKeys>);

    let refused = Arc::clone(&rig.fleet)
        .sign_in_harness(SignInHarness {
            harness: codex(),
            proxy: Some(HarnessProxy { url: String::from("proxy.example"), key: KEY.into() }),
        })
        .await
        .expect_err("not a URL");
    assert_eq!(code_of(refused), "fleet.harness_proxy_unacceptable");

    let (url, served) = proxy("200 OK", r#"{"data":[{"id":"gpt-5"},{"id":"team-model"}]}"#);
    let answered = Arc::clone(&rig.fleet)
        .sign_in_harness(SignInHarness { harness: codex(), proxy: Some(HarnessProxy { url: format!("{url}/v1"), key: KEY.into() }) })
        .await
        .expect("pressed");
    assert!(answered.signing_in);

    eventually(|| async { now(&rig).signed_in == Some(HarnessSignedIn::Proxy) }).await;
    let request = served.join().unwrap();
    assert!(request.starts_with("GET /v1/models "), "{request}");
    assert!(request.to_ascii_lowercase().contains(&format!("authorization: bearer {}", KEY.to_ascii_lowercase())), "{request}");

    let setup = now(&rig);
    assert_eq!(setup.proxy_url.as_deref(), Some(url.as_str()));
    assert!(!setup.signing_in);
    assert!(!ipc::encode(&setup).unwrap().contains(KEY), "the key was answered");
    assert_eq!(*kept.0.lock().unwrap(), Some((url.clone(), KEY.to_string())));
    assert_eq!(rig.stand_in.codex_proxy.lock().unwrap().as_ref().map(|proxy| proxy.url().to_string()), Some(url.clone()));
    // A review or a Judge press on Codex asks through it too.
    assert_eq!(rig.fleet.harness_setup().proxy().map(|proxy| proxy.url().to_string()), Some(url));

    let runs_on = rig.fleet.models_now().runs_on;
    let on_codex = runs_on.iter().find(|one| one.name == codex()).expect("Codex's models");
    let names: Vec<&str> = on_codex.models.iter().map(|model| model.name.as_str()).collect();
    assert_eq!(names, ["gpt-5", "team-model"]);
    assert_eq!(on_codex.read, ipc::ModelsRead::Read);
}

#[tokio::test]
async fn a_refused_key_is_not_kept_and_the_account_sign_in_forgets_a_proxy() {
    let rig = rig();
    let home = TempDir::new();
    let bin = planted(&rig, &home);
    let said = home.path().join("codex-was-told");
    let codex_at = script(&Path::new(&bin).join("codex"), &format!("echo \"$@\" >> '{}'\nexit 0", said.display()));
    rig.fleet.hosts().processes().codex_installed_at(codex_at);
    let kept = Arc::new(Kept::default());
    rig.fleet.keeping_proxy_keys_with(Arc::clone(&kept) as Arc<dyn ProxyKeys>);

    let (url, served) = proxy("401 Unauthorized", r#"{"error":"bad key"}"#);
    Arc::clone(&rig.fleet)
        .sign_in_harness(SignInHarness { harness: codex(), proxy: Some(HarnessProxy { url, key: KEY.into() }) })
        .await
        .expect("pressed");
    eventually(|| async { !now(&rig).signing_in }).await;
    served.join().unwrap();
    let setup = now(&rig);
    assert!(setup.why.as_deref().is_some_and(|why| why.contains("401") && !why.contains(KEY)), "{:?}", setup.why);
    assert_eq!(setup.signed_in, None);
    assert_eq!(*kept.0.lock().unwrap(), None);
    assert!(rig.stand_in.codex_proxy.lock().unwrap().is_none());

    *kept.0.lock().unwrap() = Some((String::from("http://127.0.0.1:1"), KEY.to_string()));
    *rig.stand_in.codex_proxy.lock().unwrap() = Some(CodexProxy::at("http://127.0.0.1:1").unwrap());
    Arc::clone(&rig.fleet).sign_in_harness(SignInHarness { harness: codex(), proxy: None }).await.expect("pressed");
    eventually(|| async { now(&rig).signed_in == Some(HarnessSignedIn::Account) && !now(&rig).signing_in }).await;
    // Signed in, Codex is asked which models the account offers.
    assert_eq!(std::fs::read_to_string(&said).unwrap(), "login\nlogin status\napp-server\n");
    assert_eq!(*kept.0.lock().unwrap(), None);
    assert!(rig.stand_in.codex_proxy.lock().unwrap().is_none());
    assert_eq!(rig.fleet.harness_setup().proxy(), None);
    assert_eq!(now(&rig).why, None);
}

/// Whether the models Fleet serves name Codex as a harness a Job may run on.
fn models_say_installed(rig: &Rig) -> bool {
    rig.fleet.models_now().runs_on.iter().find(|one| one.name == codex()).expect("Codex's models").installed
}

#[tokio::test]
async fn a_codex_installed_outside_armada_is_found_when_the_models_or_the_row_are_read() {
    for read_by_models in [true, false] {
        let rig = rig();
        let home = TempDir::new();
        let bin = planted(&rig, &home);
        let read = |rig: &Rig| if read_by_models { models_say_installed(rig) } else { now(rig).installed };
        assert!(!read(&rig), "nothing on the PATH yet");

        let at = script(&Path::new(&bin).join("codex"), "exit 0");
        assert!(read(&rig), "put on the PATH by something other than Fleet's install");
        assert_eq!(rig.stand_in.codex.lock().unwrap().as_deref(), Some(at.as_str()));
        assert!(now(&rig).installed && models_say_installed(&rig));
    }
}

#[tokio::test]
async fn an_account_sign_in_reads_codexs_windows_once_without_waiting_for_a_turn() {
    let rig = rig();
    let home = TempDir::new();
    let bin = planted(&rig, &home);
    rig.fleet.hosts().processes().codex_installed_at(script(&Path::new(&bin).join("codex"), "exit 0"));
    *rig.stand_in.codex_reading.lock().unwrap() = Some(CodexReading {
        windows: vec![PlanWindow { kind: "five_hour".into(), percent_used: 42, resets_at: None, band: RingBand::default() }],
        context: None,
    });
    assert!(rig.fleet.hosts().plan_usage().harnesses.is_empty());

    Arc::clone(&rig.fleet).sign_in_harness(SignInHarness { harness: codex(), proxy: None }).await.expect("pressed");

    eventually(|| async { rig.fleet.hosts().plan_usage().harnesses.first().is_some_and(|row| row.read_at.is_some()) }).await;
    let rows = rig.fleet.hosts().plan_usage().harnesses;
    assert_eq!(rows[0].windows.iter().map(|one| (one.kind.as_str(), one.percent_used)).collect::<Vec<_>>(), [("five_hour", 42)]);
}
