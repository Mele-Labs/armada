//! A feature merged, renamed or moved, and an area made, renamed, split or merged: Fleet's half. `fleet_feature_library::changing` keeps
//! the change; what stays here is who may ask, and filing the Jobs' writes again once an area moved features.

use api::Refusal;
use ipc::{AreaChanged, ChangeArea, ChangeFeature, FeatureChanged};

use crate::daemon::Fleet;

impl Fleet {
    /// `change_feature`. **Nothing is kept on a refusal.**
    pub(super) async fn feature_changed(&self, caller: Option<api::Caller>, change: ChangeFeature) -> Result<FeatureChanged, Refusal> {
        self.owner_or_operator_called(caller)?;
        self.feature_library().feature_changed(change).await
    }

    /// `change_area`. **Nothing is kept on a refusal**, and a move of features files every Job's writes again, as an upsert does.
    pub(super) async fn area_changed(&self, caller: Option<api::Caller>, change: ChangeArea) -> Result<AreaChanged, Refusal> {
        self.owner_or_operator_called(caller)?;
        self.feature_library().area_changed(change, async || self.feature_writes_refiled().await).await
    }
}
