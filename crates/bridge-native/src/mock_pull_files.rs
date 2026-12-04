//! The mock Fleet's files of #2214, which the pull requests fixture gives one file and no patches: the files a
//! forge leaves without a patch, and each read whole at the head, as `get_pull_request_file_content` answers.

use ipc::{PullRequestFile, PullRequestFilePatch, PullRequestFilePatches, PullRequestFileStatus, PullRequestPage, PullRequestSide, RepositoryFile};

/// The pull request these files are #2214's.
const KEY: &str = "armada#2214";

/// The forge's sentence for a file it sent no patch for, as Fleet words it.
const NO_PATCH: &str = "The forge sent no patch for this file. It is binary, or the change is too large for the forge to show.";

/// The file the fixture lists, with a patch of its own.
pub const PANEL: &str = "apps/desktop/src/renderer/src/shared-panel/pull-request.tsx";

/// A changed file the forge sent a patch for.
pub const FORGE: &str = "crates/fleet/src/forge.rs";

/// An added file too long for the forge to send a patch for.
pub const ADDED: &str = "crates/fleet/src/forge_reread.rs";

/// The added file's text at the head: a Rust module long enough to scroll.
fn added_text() -> String {
    let mut text = String::from("//! Reading the forge again when it answers with nothing.\n\nuse std::time::Duration;\n\n/// How long to wait before each read again.\nconst WAITS: [u64; 4] = [1, 2, 4, 8];\n");
    for at in 0..40 {
        text.push_str(&format!(
            "\n/// Read {at} of the forge's answer, again while it is empty.\npub fn reread_{at}(read: impl Fn() -> Option<String>) -> Option<String> {{\n    for wait in WAITS {{\n        if let Some(answer) = read().filter(|answer| !answer.is_empty()) {{\n            return Some(answer);\n        }}\n        std::thread::sleep(Duration::from_secs(wait));\n    }}\n    None\n}}\n"
        ));
    }
    text
}

fn patch_of(path: &str, patch: Option<String>) -> PullRequestFilePatch {
    let said = patch.is_none().then(|| NO_PATCH.to_string());
    PullRequestFilePatch { manifest_id: ipc::ManifestId::carried("armada"), number: 2214, path: path.to_string(), patch, said, blob: None }
}

/// #2214's page with the files the fixture leaves out.
pub fn grown(key: &str, mut page: PullRequestPage) -> PullRequestPage {
    if key != KEY {
        return page;
    }
    let lines = added_text().lines().count() as u64;
    page.files.push(PullRequestFile { path: FORGE.to_string(), additions: 4, deletions: 1, status: PullRequestFileStatus::Modified });
    page.files.push(PullRequestFile { path: ADDED.to_string(), additions: lines, deletions: 0, status: PullRequestFileStatus::Added });
    page
}

/// #2214's patches: the panel file's, and none for the added file.
pub fn patches(key: &str) -> Option<PullRequestFilePatches> {
    (key == KEY).then(|| {
        let panel = "@@ -12,7 +12,9 @@ export function PullRequestPanel({ pull }: Props) {\n   const page = usePullRequestPage(pull);\n-  const ready = useReady(pull);\n+  const ready = useReady(pull, {\n+    readAgain: true,\n+  });\n   if (!page) {\n     return <Skeleton />;\n   }";
        let forge = "@@ -40,9 +40,12 @@ impl Forge {\n     /// The pull request's page, as the forge answers it.\n     pub fn page(&self, number: u64) -> Option<Page> {\n-        self.read(number)\n+        // An empty answer is read again before it is believed.\n+        let read = || self.read(number).filter(|page| !page.files.is_empty());\n+        crate::forge_reread::reread_0(|| read().map(|page| page.body))?;\n+        self.read(number)\n     }\n \n     fn read(&self, number: u64) -> Option<Page> {\n         let answer = self.client.get(&format!(\"pulls/{number}\")).ok()?;";
        PullRequestFilePatches { files: vec![patch_of(PANEL, Some(panel.to_string())), patch_of(FORGE, Some(forge.to_string())), patch_of(ADDED, None)] }
    })
}

/// A file of #2214 whole at `side`; a file not there is the refusal Fleet gives.
pub fn content(key: &str, path: &str, side: PullRequestSide) -> Option<Result<RepositoryFile, String>> {
    if key != KEY {
        return None;
    }
    Some(match (path, side) {
        (ADDED, PullRequestSide::Head) => Ok(RepositoryFile::Text { text: added_text(), media_type: "text/plain".to_string() }),
        _ => Err(format!("pull request 2214 has no file {path} there")),
    })
}
