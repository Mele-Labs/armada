//! What a caller scoped to one repository is listed: the slots and servers its
//! Manifest owns. Absent a Manifest, every one. `#987`.

use api::{Refusal, DOOR_PATH};
use ipc::{ManifestId, ServerList, WireError, WorktreesHeld};

use crate::daemon::Fleet;
use crate::refusing::UNACCEPTABLE;

impl Fleet {
    /// The Manifest a door session is answered inside: the one its relay
    /// named, refused where Fleet does not serve it. **Refused where none is
    /// named, never the first repository's**, which would be another
    /// repository's for a caller standing anywhere else. `armada-1026`.
    pub fn door_scope(&self, named: Option<ManifestId>) -> Result<ManifestId, Refusal> {
        let Some(named) = named else {
            // Serving none, that is the answer, and there is no Manifest to name.
            self.served_named(None)?;
            let said = format!(
                "the door was called without `?manifest_id=`. Post to \
                 `{DOOR_PATH}?manifest_id=<id>` naming the Manifest your job stands in, one of \
                 `{}`, or to `{}` from a folder with no armada.yml; `armada mcp` names it from \
                 where it runs",
                self.held_manifests(),
                api::door_without_a_manifest(),
            );
            return Err(Refusal::Unacceptable(WireError::raised(UNACCEPTABLE, said, self.run_id())));
        };
        Ok(ManifestId::from(self.served_named(Some(&named))?.manifest().id()))
    }

    /// The Manifest named, checked served; a list is never narrowed to one
    /// Fleet does not hold.
    fn scoped(&self, within: Option<ManifestId>) -> Result<Option<ManifestId>, Refusal> {
        match within {
            None => Ok(None),
            Some(named) => Ok(Some(ManifestId::from(
                self.served_named(Some(&named))?.manifest().id(),
            ))),
        }
    }

    pub fn servers_within(&self, within: Option<ManifestId>) -> Result<ServerList, Refusal> {
        let within = self.scoped(within)?;
        let mut listed = self.server_list();
        listed.servers.retain(|server| match (&within, &server.manifest_id) {
            (None, _) => true,
            (Some(named), Some(owner)) => owner == named,
            (Some(_), None) => false,
        });
        Ok(listed)
    }

    pub fn worktrees_within(
        &self,
        mut held: WorktreesHeld,
        within: Option<ManifestId>,
    ) -> Result<WorktreesHeld, Refusal> {
        let within = self.scoped(within)?;
        held.slots.retain(|one| {
            within
                .as_ref()
                .is_none_or(|named| *named == one.manifest_id)
        });
        Ok(held)
    }
}
