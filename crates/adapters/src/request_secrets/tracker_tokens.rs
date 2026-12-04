//! A tracker mod's token, kept **in the item its `[credential]` reads**: the service is the one the mod names, so the
//! mod reads what Bridge kept without changing how it reads. One item, never in parts, since the mod reads one.
//!
//! **An item already under that service is the one written**, by its own account, because a mod that names no account
//! reads whichever item holds the service: a second one beside it would leave which is read to the keychain.

use std::process::{Command, Stdio};

use adapter_traits::{Secret, SecretError, SecretVariable};

use super::{hex, quoted, status_of, value_fits, without_newline, KeychainSecrets, LINE_MOST, NO_SUCH_ITEM, PART, SECURITY};

/// The account a new item is kept under. Nothing reads it: a mod reads by service.
pub const TRACKER_TOKEN_ACCOUNT: &str = "armada";

/// The service is the variable's `name`; the rest of it is not read.
fn service_of(variable: &SecretVariable) -> Result<&str, SecretError> {
    let service = variable.name.as_str();
    match !service.trim().is_empty() && !service.contains(['\n', '\r']) {
        true => Ok(service),
        false => Err(SecretError::Refused(String::from("a tracker's keychain service is one line with words in it"))),
    }
}

/// `security find-generic-password` for `service`, with `-a account` where one is named and `-w` where `reading`.
fn finding(keychains: &KeychainSecrets, service: &str, account: Option<&str>, reading: bool) -> Command {
    let mut command = Command::new(SECURITY);
    command.args(["find-generic-password", "-s", service]);
    if let Some(account) = account {
        command.args(["-a", account]);
    }
    if reading {
        command.arg("-w");
    }
    if let Some(keychain) = &keychains.keychain {
        command.arg(keychain);
    }
    command.stdin(Stdio::null());
    command
}

/// The attributes of the item under `service`, which **never carry its value**: `-w` is not passed. `None` where there
/// is none.
fn attributes(keychains: &KeychainSecrets, service: &str) -> Result<Option<String>, SecretError> {
    let out = finding(keychains, service, None, false)
        .output()
        .map_err(|why| SecretError::Unkept(format!("{SECURITY} would not start: {why}")))?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).into_owned())),
        Some(NO_SUCH_ITEM) => Ok(None),
        _ => Err(SecretError::Unkept(format!(
            "the Keychain would not look up {service}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))),
    }
}

/// The account `security` printed among an item's attributes, where it is plain text.
pub(crate) fn account_in(attributes: &str) -> Option<String> {
    attributes.lines().find_map(|line| {
        let quoted = line.trim().strip_prefix("\"acct\"<blob>=\"")?;
        quoted.strip_suffix('"').map(str::to_string)
    })
}

/// The account the token for `service` is kept under: the existing item's, else [`TRACKER_TOKEN_ACCOUNT`].
fn account_of(keychains: &KeychainSecrets, service: &str) -> Result<String, SecretError> {
    let found = attributes(keychains, service)?;
    Ok(found.as_deref().and_then(account_in).unwrap_or_else(|| TRACKER_TOKEN_ACCOUNT.to_string()))
}

pub(super) fn read(keychains: &KeychainSecrets, variable: &SecretVariable) -> Result<Option<Secret<String>>, SecretError> {
    let service = service_of(variable)?;
    let account = account_of(keychains, service)?;
    let out = finding(keychains, service, Some(&account), true)
        .output()
        .map_err(|why| SecretError::Unkept(format!("{SECURITY} would not start: {why}")))?;
    match out.status.code() {
        Some(0) => String::from_utf8(without_newline(out.stdout))
            .map(|value| Some(Secret::new(value)))
            .map_err(|_| SecretError::Unkept(format!("the value kept for {service} is not text"))),
        Some(NO_SUCH_ITEM) => Ok(None),
        _ => Err(SecretError::Unkept(format!("the Keychain would not read {service}: {}", String::from_utf8_lossy(&out.stderr).trim()))),
    }
}

pub(super) fn is_kept(keychains: &KeychainSecrets, variable: &SecretVariable) -> Result<bool, SecretError> {
    Ok(attributes(keychains, service_of(variable)?)?.is_some())
}

pub(super) fn keep(keychains: &KeychainSecrets, variable: &SecretVariable, value: Secret<String>) -> Result<(), SecretError> {
    value_fits(value.expose())?;
    if value.expose().len() > PART {
        return Err(SecretError::Refused(format!("a tracker's token is at most {PART} characters")));
    }
    let service = service_of(variable)?;
    let account = account_of(keychains, service)?;
    let mut line = format!("add-generic-password -U -s {} -a {} -X {}", quoted(service), quoted(&account), hex(value.expose().as_bytes()));
    if let Some(keychain) = &keychains.keychain {
        line.push(' ');
        line.push_str(&quoted(&keychain.to_string_lossy()));
    }
    line.push('\n');
    if line.len() > LINE_MOST {
        return Err(SecretError::Refused(String::from("the service's name and the keychain's path are too long for security to be given the token")));
    }
    let said = keychains.interactive(line)?;
    // `security -i` can exit 0 on a line that failed, so what was written is read back.
    match read(keychains, variable).ok().flatten() {
        Some(kept) if kept.expose() == value.expose() => Ok(()),
        _ => Err(SecretError::Unkept(format!("the Keychain did not keep {service}: {}", status_of(&said)))),
    }
}

pub(super) fn forget(keychains: &KeychainSecrets, variable: &SecretVariable) -> Result<(), SecretError> {
    let service = service_of(variable)?;
    let account = account_of(keychains, service)?;
    let mut command = Command::new(SECURITY);
    command.args(["delete-generic-password", "-s", service, "-a", &account]);
    if let Some(keychain) = &keychains.keychain {
        command.arg(keychain);
    }
    let out = command
        .stdin(Stdio::null())
        .output()
        .map_err(|why| SecretError::Unkept(format!("{SECURITY} would not start: {why}")))?;
    match out.status.code() {
        Some(0) | Some(NO_SUCH_ITEM) => Ok(()),
        _ => Err(SecretError::Unkept(format!("the Keychain would not delete {service}: {}", String::from_utf8_lossy(&out.stderr).trim()))),
    }
}
