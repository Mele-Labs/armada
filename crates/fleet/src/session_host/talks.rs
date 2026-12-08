//! His one message box to a project's first mate, sorted into talks. **The sorting is the first mate's, never Fleet's**:
//! a message he sends names the item on his screen, Fleet puts one line naming it ahead of his words, and the first mate
//! says which talk its replies join with `join_talk`, an item of its own waiting list or the plain conversation. Fleet
//! keeps that talk in force and stamps it on each reply after it. `crates/ipc/operations/join_talk.toml`.

use std::sync::Arc;

use api::Refusal;
use ipc::{JoinTalk, SessionRecord, TALK_ITEM_UNKNOWN};

use crate::daemon::Fleet;

impl Fleet {
    /// `join_talk`: the talk the first mate's next replies join, kept until it names another. A blank item is the plain
    /// conversation, kept as the empty string.
    pub async fn talk_joined(self: &Arc<Self>, join: JoinTalk) -> Result<SessionRecord, Refusal> {
        let id = self.operator_called(api::asking())?;
        let item = join.item.as_deref().map(str::trim).unwrap_or_default().to_string();
        if !item.is_empty() {
            let open = self.waiting_now(&id).await?;
            if !open.iter().any(|one| one.id == item) {
                let items: Vec<&str> = open.iter().map(|one| one.id.as_str()).collect();
                let items = if items.is_empty() { String::from("none") } else { items.join(", ") };
                return Err(self.hosted_refusal(TALK_ITEM_UNKNOWN, &format!("{item} is not on your waiting list. Its items are {items}")));
            }
        }
        self.hosts().of(&id).state().talk = Some(item);
        self.published_hosted(&id).await
    }

    /// The line ahead of his words naming the item of `session`'s waiting list on his screen as he sent, where it is
    /// one. An id not on the list now names nothing.
    pub async fn on_screen_line(&self, session: &str, on_screen: Option<&str>) -> Option<String> {
        let item = on_screen.map(str::trim).filter(|item| !item.is_empty())?;
        let open = self.waiting_now(session).await.ok()?;
        let shown = open.iter().find(|one| one.id == item)?;
        Some(format!("He wrote this with your item {} on his screen: {}", shown.id, shown.text))
    }
}
