//! The Vitals page's routes: the machine over a span, and a change to one of its limits, each a request off the main thread on
//! the port the Fleet connection read. `crates/ipc/operations/get_vitals.toml` and `change_limit.toml`; the readings that follow
//! come as `vitals.changed` on the connection's stream (`fleet.rs`).

use gpui::{App, Task};
use ipc::{ChangeLimit, LimitChanged, Vitals};

use super::model::Span;
use crate::settings::wire::{body, request, Ask, Refused};

/// `GET /vitals?span=15m|1h|6h|24h`.
pub fn vitals(port: u16, span: Span, cx: &App) -> Task<Result<Vitals, Refused>> {
    request(port, Ask::Get(format!("/vitals?span={}", span.label())), "Vitals", cx)
}

/// `POST /limits/change`: a limit set, or a logged change undone.
pub fn change(port: u16, ask: &ChangeLimit, cx: &App) -> Task<Result<LimitChanged, Refused>> {
    request(port, Ask::Post("/limits/change".into(), body(ask)), "LimitChanged", cx)
}
