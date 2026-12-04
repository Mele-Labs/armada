//! The Keychain's secret variables, in a throwaway keychain under `/tmp`. **Never the login
//! keychain**: every item is written to a keychain made for the case and deleted after it, so the
//! person's own keychain and its search list are never touched.

use adapter_traits::{RequestSecrets, Secret, SecretError, SecretVariable};

use crate::KeychainSecrets;

fn variable(environment: &str, name: &str) -> SecretVariable {
    SecretVariable { repository: "acme--shop".to_string(), environment: environment.to_string(), name: name.to_string() }
}

#[cfg(target_os = "macos")]
fn security(args: &[&str]) {
    let status = std::process::Command::new("/usr/bin/security").args(args).status().expect("security runs");
    assert!(status.success(), "security {args:?}");
}

/// A keychain made for one case, deleted when it goes.
#[cfg(target_os = "macos")]
struct Throwaway {
    keychain: std::path::PathBuf,
}

#[cfg(target_os = "macos")]
impl Throwaway {
    fn made(name: &str) -> Throwaway {
        let keychain = std::path::PathBuf::from(format!("/tmp/armada-secrets-{name}-{}.keychain-db", std::process::id()));
        let _ = std::fs::remove_file(&keychain);
        let path = keychain.to_str().unwrap();
        security(&["create-keychain", "-p", "x", path]);
        security(&["unlock-keychain", "-p", "x", path]);
        Throwaway { keychain }
    }

    fn secrets(&self) -> KeychainSecrets {
        KeychainSecrets::in_keychain(&self.keychain)
    }
}

#[cfg(target_os = "macos")]
impl Drop for Throwaway {
    fn drop(&mut self) {
        let _ = std::process::Command::new("/usr/bin/security")
            .args(["delete-keychain", self.keychain.to_str().unwrap()])
            .status();
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_secret_is_kept_read_back_whole_and_forgotten() {
    let throwaway = Throwaway::made("kept");
    let secrets = throwaway.secrets();
    // An environment's name may hold a space and a quote; the value a space, a quote and `;`.
    let token = variable("my \"staging\"", "token");
    let value = "Bearer a b\"c; d=e";
    assert!(!secrets.is_kept(&token).expect("asked"));
    assert!(secrets.read(&token).expect("read").is_none());
    secrets.keep(&token, Secret::new(value.to_string())).expect("kept");
    assert!(secrets.is_kept(&token).expect("asked"));
    assert_eq!(secrets.read(&token).expect("read").expect("held").expose(), value);
    assert!(secrets.read(&variable("my \"staging\"", "other")).expect("read").is_none());
    assert!(secrets.read(&variable("production", "token")).expect("read").is_none(), "an item per environment");

    secrets.keep(&token, Secret::new("second-value".to_string())).expect("replaced");
    assert_eq!(secrets.read(&token).unwrap().unwrap().expose(), "second-value");

    secrets.forget(&token).expect("forgotten");
    assert!(!secrets.is_kept(&token).unwrap());
    secrets.forget(&token).expect("forgetting twice is not an error");
}

/// A browser's cookie: kB of `name=value; ` pairs holding `%`, `|` and JSON-ish text.
fn cookie(length: usize) -> String {
    let pair = "sess_id=a%7B%22u%22%3A42%7D|x; theme=dark; ";
    pair.repeat(length / pair.len() + 1)[..length].to_string()
}

#[test]
fn no_line_security_is_given_for_a_long_secret_passes_what_it_reads_in_one() {
    let keychain = std::path::Path::new("/tmp/armada-secrets-a-keychain-path-of-some-length.keychain-db");
    let lines = crate::request_secrets::keep_lines("acme--shop/qa-9/cookie", &cookie(4096), Some(keychain)).expect("lines");
    for line in &lines {
        // `security -i` reads 4095 bytes a line and runs what follows as another command.
        assert!(line.len() <= 4095, "a line of {} bytes", line.len());
        assert!(line.ends_with(&format!("{:?}\n", keychain.to_str().unwrap())), "every line names the keychain");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_cookie_of_kilobytes_is_kept_whole_replaced_by_a_shorter_one_and_forgotten() {
    let throwaway = Throwaway::made("cookie");
    let secrets = throwaway.secrets();
    let session = variable("qa-9", "cookie");
    let long = cookie(4096);
    assert!(long.contains(';') && long.contains('=') && long.contains('%') && long.contains('|'));
    secrets.keep(&session, Secret::new(long.clone())).expect("kept");
    assert_eq!(secrets.read(&session).expect("read").expect("held").expose(), &long);

    // The longer value's later parts must not be read as the end of the shorter one.
    let short = cookie(1600);
    secrets.keep(&session, Secret::new(short.clone())).expect("replaced");
    assert_eq!(secrets.read(&session).unwrap().unwrap().expose(), &short);

    secrets.keep(&session, Secret::new(long.clone())).expect("kept again");
    secrets.forget(&session).expect("forgotten");
    assert!(!secrets.is_kept(&session).unwrap());
    let part = std::process::Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", crate::request_secrets::SECRET_PART_SERVICE, "-a", "acme--shop/qa-9/cookie/1"])
        .arg(&throwaway.keychain)
        .status()
        .unwrap();
    assert_eq!(part.code(), Some(44), "no part is left behind");
}

#[test]
fn a_failed_save_names_the_keychains_status_and_never_an_echoed_line() {
    let said = "security: unknown command \"6162633d\"\n\
                security: SecKeychainItemCreateFromContent (/tmp/a.keychain-db): User canceled the operation.\n\
                add-generic-password: returned -128\n";
    let status = crate::request_secrets::status_of(said);
    assert_eq!(status, "OSStatus -128, User canceled the operation.");
    assert_eq!(crate::request_secrets::status_of("security: unknown command \"6162633d\"\n"), "security named no status");
}

#[test]
fn a_value_that_does_not_fit_is_refused_before_the_keychain_is_asked_and_not_repeated() {
    let folder = std::env::temp_dir().join(format!("armada-secrets-refused-{}", std::process::id()));
    // A keychain path nothing is at: a refusal must come before it is reached.
    let secrets = KeychainSecrets::in_keychain(&folder.join("none.keychain-db"));
    for value in ["", "two\nlines", "caf\u{e9}"] {
        let refused = secrets.keep(&variable("staging", "token"), Secret::new(value.to_string())).unwrap_err();
        assert!(matches!(&refused, SecretError::Refused(why) if !why.contains("lines")), "{refused:?}");
    }
}

#[cfg(target_os = "macos")]
#[test]
fn a_metric_token_is_kept_under_its_credentials_name_and_apart_from_the_requests_variables() {
    let throwaway = Throwaway::made("metric");
    let tokens = KeychainSecrets::metric_tokens_in_keychain(&throwaway.keychain);
    let sentry = SecretVariable { repository: String::new(), environment: String::new(), name: "sentry".to_string() };
    assert!(tokens.read(&sentry).expect("read").is_none());
    tokens.keep(&sentry, Secret::new("sntrys_abc".to_string())).expect("kept");
    assert_eq!(tokens.read(&sentry).unwrap().unwrap().expose(), "sntrys_abc");
    let found = std::process::Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", "armada-metric-token", "-a", "sentry", "-w", throwaway.keychain.to_str().unwrap()])
        .output()
        .expect("security runs");
    assert!(found.status.success(), "one item per tool, its account the credential's name");
    assert!(throwaway.secrets().read(&sentry).unwrap().is_none(), "a request's variables are a service of their own");
    tokens.forget(&sentry).expect("forgotten");
    assert!(!tokens.is_kept(&sentry).unwrap());
}

/// A tracker mod that reads its token from `service` in `keychain`, and lists nothing with it.
#[cfg(target_os = "macos")]
fn keychain_tracker(service: &str, keychain: &std::path::Path) -> crate::taught_tracker::TaughtTracker {
    let guide = super::taught_tracker::GUIDE;
    let file = format!(
        "{guide}\n[credential]\nargv = [\"/usr/bin/security\", \"find-generic-password\", \"-s\", \"{service}\", \"-w\", \"{}\"]\n\
         how = \"A tracker token with read access\"\nurl = \"https://tracker.example/settings/tokens\"\n\n\
         [search]\ntransport = \"cli\"\nargv = [\"/bin/sh\", \"-c\", \"echo []\", \"sh\", \"{{credential}}\", \"{{query}}\"]\nmap = \".\"\n\n\
         [read]\ntransport = \"cli\"\nargv = [\"/bin/sh\", \"-c\", \"echo null\", \"sh\", \"{{reference}}\"]\nmap = \".\"\n",
        keychain.display()
    );
    crate::taught_tracker::TaughtTracker::over(crate::taught_tracker::read(&file).expect("it reads"))
}

#[cfg(target_os = "macos")]
#[test]
fn a_keychain_without_the_trackers_token_says_it_needs_one_with_what_to_make_and_where() {
    use adapter_traits::Tracker;
    let throwaway = Throwaway::made("tracker-missing");
    let refused = keychain_tracker("acme-tracker-token", &throwaway.keychain).open_issues("/repo").expect_err("no token");
    assert!(refused.said.starts_with("the credential was not read: "), "{}", refused.said);
    let needed = refused.needs_token.expect("a missing item is a token to keep, not any failure");
    assert_eq!(needed.how.as_deref(), Some("A tracker token with read access"));
    assert_eq!(needed.url.as_deref(), Some("https://tracker.example/settings/tokens"));
}

#[cfg(target_os = "macos")]
#[test]
fn a_tracker_token_is_kept_in_the_item_its_mod_reads_and_over_one_already_there() {
    use adapter_traits::Tracker;
    let throwaway = Throwaway::made("tracker");
    let tokens = KeychainSecrets::tracker_tokens_in_keychain(&throwaway.keychain);
    let acme = SecretVariable { repository: String::new(), environment: String::new(), name: "acme-tracker-token".to_string() };
    assert!(!tokens.is_kept(&acme).expect("asked"));
    tokens.keep(&acme, Secret::new("tok-first".to_string())).expect("kept");
    assert!(tokens.is_kept(&acme).expect("asked"));
    keychain_tracker("acme-tracker-token", &throwaway.keychain).open_issues("/repo").expect("the mod reads what was kept");

    // An item someone made under the service is the one written, so the mod never has two to choose from.
    let other = SecretVariable { name: "made-by-hand".to_string(), ..acme.clone() };
    let path = throwaway.keychain.to_str().unwrap();
    security(&["add-generic-password", "-s", "made-by-hand", "-a", "nick", "-w", "tok-old", path]);
    tokens.keep(&other, Secret::new("tok-new".to_string())).expect("kept");
    let found = std::process::Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", "made-by-hand", "-a", "nick", "-w", path])
        .output()
        .expect("security runs");
    assert_eq!(String::from_utf8_lossy(&found.stdout).trim(), "tok-new");
    let armada = std::process::Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", "made-by-hand", "-a", crate::TRACKER_TOKEN_ACCOUNT, path])
        .output()
        .expect("security runs");
    assert!(!armada.status.success(), "no second item beside it");

    let long = "t".repeat(1501);
    assert!(matches!(tokens.keep(&acme, Secret::new(long)), Err(SecretError::Refused(_))));
    tokens.forget(&acme).expect("forgotten");
    assert!(!tokens.is_kept(&acme).unwrap());
}

#[test]
fn the_account_of_an_item_is_read_from_its_attributes_alone() {
    let printed = "keychain: \"/tmp/k.keychain-db\"\nattributes:\n    \"acct\"<blob>=\"nick\"\n    \"svce\"<blob>=\"acme\"\n";
    assert_eq!(crate::request_secrets::account_in(printed).as_deref(), Some("nick"));
    assert_eq!(crate::request_secrets::account_in("attributes:\n    \"acct\"<blob>=<NULL>\n"), None);
}
