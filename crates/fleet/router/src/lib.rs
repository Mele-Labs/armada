//! The router that ships, over a Fleet, built once for every test program that sends it a request.

use std::sync::Arc;

use fleet::Fleet;
use ipc::RunId;

/// `api::router` over `fleet`, serving its events, as `armada` serves it.
pub fn served(fleet: &Arc<Fleet>) -> axum::Router {
    api::router(api::Served::sharing(Arc::clone(fleet), RunId::carried("01RUN"), fleet.events()))
}
