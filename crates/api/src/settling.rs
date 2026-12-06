//! settings.json, read and saved: `limiting`'s shape over the whole file.
//!
//! **No `Resolved` extractor and no path parameter.** The settings are the
//! Machine's, beside `/limits` and for its reason: nothing about them is a Job's.

use axum::body::Bytes;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::Response;
use ipc::SaveSettings;

use crate::answers::{answer, refused, undecodable};
use crate::served::Served;

/// Every setting, and the last hand edit refused, if one stands.
pub(crate) async fn get_settings(State(served): State<Served>) -> Response {
    match served.settings().get_settings().await {
        Ok(settings) => answer(StatusCode::OK, &settings, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Change keys and answer with every setting. **A body that is not a set of
/// changes is undecodable**; a key or value the table refuses is the daemon's
/// refusal, by name, and nothing is written.
pub(crate) async fn save_settings(
    State(served): State<Served>,
    body: Bytes,
) -> Response {
    let save: SaveSettings = match ipc::decode_body("settings to save", &body) {
        Ok(save) => save,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.settings().save_settings(save).await {
        Ok(settings) => answer(StatusCode::OK, &settings, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Whether this Mac serves the phone app.
pub(crate) async fn get_phone(State(served): State<Served>) -> Response {
    match served.settings().get_phone().await {
        Ok(phone) => answer(StatusCode::OK, &phone, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// How far this Mac's setup for his other Macs has come.
pub(crate) async fn get_mac_setup(State(served): State<Served>) -> Response {
    match served.settings().get_mac_setup().await {
        Ok(setup) => answer(StatusCode::OK, &setup, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Run this Mac's setup for his other Macs from where it stands. It takes no body.
pub(crate) async fn set_up_mac(State(served): State<Served>) -> Response {
    match served.settings().set_up_mac().await {
        Ok(setup) => answer(StatusCode::OK, &setup, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Opt this Mac in or out of serving the phone, and answer where it stands.
pub(crate) async fn set_phone(State(served): State<Served>, body: Bytes) -> Response {
    let set: ipc::SetPhoneGateway = match ipc::decode_body("whether to serve the phone", &body) {
        Ok(set) => set,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.settings().set_phone(set).await {
        Ok(phone) => answer(StatusCode::OK, &phone, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Every harness Fleet installs and signs in, and where each stands.
pub(crate) async fn get_harness_setup(State(served): State<Served>) -> Response {
    match served.settings().get_harness_setup().await {
        Ok(setups) => answer(StatusCode::OK, &setups, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Install a harness, in the background, and answer where it stands.
pub(crate) async fn install_harness(State(served): State<Served>, body: Bytes) -> Response {
    let install: ipc::InstallHarness = match ipc::decode_body("a harness to install", &body) {
        Ok(install) => install,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.settings_shared().install_harness(install).await {
        Ok(setup) => answer(StatusCode::OK, &setup, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}

/// Sign a harness in, in the background, and answer where it stands. **The body may carry a key**:
/// what is undecodable about it is said by the decoder, which names no value.
pub(crate) async fn sign_in_harness(State(served): State<Served>, body: Bytes) -> Response {
    let sign_in: ipc::SignInHarness = match ipc::decode_body("a harness to sign in", &body) {
        Ok(sign_in) => sign_in,
        Err(why) => return undecodable(&why.to_string(), served.run_id()),
    };
    match served.settings_shared().sign_in_harness(sign_in).await {
        Ok(setup) => answer(StatusCode::OK, &setup, served.run_id()),
        Err(refusal) => refused(refusal),
    }
}
