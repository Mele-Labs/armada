//! A cleanup queue held in memory: the open issues a test planted, and every bug filed and comment added. A search
//! matches its words as one phrase within a title, in any case, as `bd search` does. **It can be held**, so every
//! call waits as a slow `bd` would until the test lets it go.

use std::sync::{Condvar, Mutex};

use adapter_traits::{CleanupQueue, NotTracked, QueuedIssue};

/// A bug filed in a [`FakeCleanupQueue`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FiledBug {
    pub reference: String,
    pub title: String,
    pub body: String,
    pub priority: u8,
}

#[derive(Debug, Default)]
pub struct FakeCleanupQueue {
    open: Mutex<Vec<QueuedIssue>>,
    filed: Mutex<Vec<FiledBug>>,
    comments: Mutex<Vec<(String, String)>>,
    /// The titles whose bug the fake refuses to file.
    refusing: Mutex<Vec<String>>,
    held: Mutex<bool>,
    let_go: Condvar,
}

impl FakeCleanupQueue {
    pub fn empty() -> FakeCleanupQueue {
        FakeCleanupQueue::default()
    }

    /// An open issue titled `title`, as another Job filed it.
    pub fn holding(self, reference: &str, title: &str) -> FakeCleanupQueue {
        self.open.lock().expect("not poisoned").push(QueuedIssue { reference: reference.to_string(), title: title.to_string() });
        self
    }

    /// Refuse to file a bug titled `title`, as `bd` failing would.
    pub fn refusing(self, title: &str) -> FakeCleanupQueue {
        self.refusing.lock().expect("not poisoned").push(title.to_string());
        self
    }

    /// Every call waits from now until [`FakeCleanupQueue::release`].
    pub fn hold(&self) {
        *self.held.lock().expect("not poisoned") = true;
    }

    pub fn release(&self) {
        *self.held.lock().expect("not poisoned") = false;
        self.let_go.notify_all();
    }

    fn waited(&self) {
        let held = self.held.lock().expect("not poisoned");
        drop(self.let_go.wait_while(held, |held| *held).expect("not poisoned"));
    }

    /// Every bug filed, in order.
    pub fn filed(&self) -> Vec<FiledBug> {
        self.filed.lock().expect("not poisoned").clone()
    }

    /// Every comment added, as the issue and its text, in order.
    pub fn comments(&self) -> Vec<(String, String)> {
        self.comments.lock().expect("not poisoned").clone()
    }
}

impl CleanupQueue for FakeCleanupQueue {
    fn open_matching(&self, _in_repo: &str, words: &str) -> Result<Vec<QueuedIssue>, NotTracked> {
        self.waited();
        let words = words.to_lowercase();
        Ok(self.open.lock().expect("not poisoned").iter().filter(|one| one.title.to_lowercase().contains(&words)).cloned().collect())
    }

    fn file_bug(&self, _in_repo: &str, title: &str, body: &str, priority: u8) -> Result<String, NotTracked> {
        self.waited();
        if self.refusing.lock().expect("not poisoned").iter().any(|one| one == title) {
            return Err(NotTracked::of("filing a cleanup issue", "the fake bd refused it"));
        }
        let mut filed = self.filed.lock().expect("not poisoned");
        let reference = format!("cleanup-{}", filed.len() + 1);
        filed.push(FiledBug { reference: reference.clone(), title: title.to_string(), body: body.to_string(), priority });
        // Filed is open, so a later search finds it.
        self.open.lock().expect("not poisoned").push(QueuedIssue { reference: reference.clone(), title: title.to_string() });
        Ok(reference)
    }

    fn comment(&self, _in_repo: &str, reference: &str, text: &str) -> Result<(), NotTracked> {
        self.waited();
        if !self.open.lock().expect("not poisoned").iter().any(|one| one.reference == reference) {
            return Err(NotTracked::of("adding to a cleanup issue", format!("no issue found matching \"{reference}\"")));
        }
        self.comments.lock().expect("not poisoned").push((reference.to_string(), text.to_string()));
        Ok(())
    }
}
