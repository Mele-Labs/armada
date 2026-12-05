//! The mock Fleet's files of #2214, which the pull requests fixture gives one file and no patches: the files a
//! forge leaves without a patch, a picture, a Markdown file, and each read whole as `get_pull_request_file_content`
//! answers.

use ipc::{PullRequestFile, PullRequestFilePatch, PullRequestFilePatches, PullRequestFileStatus, PullRequestPage, PullRequestSide, RepositoryFile};

/// The pull request these files are #2214's.
const KEY: &str = "armada#2214";

/// The forge's sentence for a file it sent no patch for, as Fleet words it.
const NO_PATCH: &str = "The forge sent no patch for this file. It is binary, or the change is too large for the forge to show.";

/// The file the fixture lists, with a patch of its own.
pub const PANEL: &str = "apps/desktop/src/renderer/src/shared-panel/pull-request.tsx";

/// A changed file the forge sent a patch for.
pub const FORGE: &str = "crates/fleet/src/forge.rs";

/// An added Markdown file, with a patch.
pub const MARKDOWN: &str = "docs/concepts/forge-reread.md";

/// A changed picture: the forge sends no patch for its bytes.
pub const PICTURE: &str = "docs/pictures/pull-panel.png";

/// The Markdown file's text at the head.
const MARKDOWN_TEXT: &str = "# Reading the forge again\n\nThe forge sometimes answers a pull request's page with no files. Fleet reads it again before it believes the answer.\n\n## When it reads again\n\n- After 1, 2, 4 and 8 seconds.\n- Only while the answer is empty.\n\n> A page with files is kept at once.\n\nThe waits are `WAITS` in `forge_reread.rs`.\n";

/// The picture at `side`: the panel's head row, its button grey at the base and blue at the head.
fn picture(side: PullRequestSide) -> Option<Vec<u8>> {
    use resvg::{tiny_skia, usvg};
    let button = match side {
        PullRequestSide::Base => "#4b5563",
        PullRequestSide::Head => "#3b82f6",
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="400" viewBox="0 0 640 400">
<rect width="640" height="400" rx="14" fill="#0f141b"/>
<rect x="24" y="24" width="592" height="56" rx="10" fill="#1a212b"/>
<rect x="44" y="44" width="220" height="16" rx="8" fill="#3a4556"/>
<rect x="476" y="36" width="120" height="32" rx="8" fill="{button}"/>
<rect x="24" y="104" width="592" height="272" rx="10" fill="#161c25"/>
<rect x="48" y="132" width="420" height="12" rx="6" fill="#2b3442"/><rect x="48" y="160" width="360" height="12" rx="6" fill="#2b3442"/>
<rect x="48" y="188" width="400" height="12" rx="6" fill="#2b3442"/>
</svg>"##
    );
    let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).ok()?;
    let mut pixmap = tiny_skia::Pixmap::new(640, 400)?;
    resvg::render(&tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    pixmap.encode_png().ok()
}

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

/// How many files make #2214 large, each a few hundred lines changed.
const LARGE: usize = 24;

/// One of the files that make #2214 large.
fn large_path(at: usize) -> String {
    format!("crates/fleet/src/forge/answer_{at:02}.rs")
}

/// A large file's patch: 160 lines at the base, 180 at the head, every fourth line changed and twenty added at the end.
fn large_patch(at: usize) -> String {
    let mut rows = vec![format!("@@ -1,160 +1,180 @@ impl Answer{at:02} {{")];
    for line in 0..160 {
        if line % 4 == 0 {
            rows.push(format!("-    let field_{at}_{line} = answer.get(\"field_{line}\").and_then(Value::as_str).unwrap_or_default();"));
            rows.push(format!("+    let field_{at}_{line} = answer.get(\"field_{line}\").and_then(Value::as_str).map(str::trim).unwrap_or_default();"));
        } else {
            rows.push(format!("     let count_{at}_{line}: u64 = answer.get(\"count_{line}\").and_then(Value::as_u64).unwrap_or({line});"));
        }
    }
    rows.extend((0..20).map(|line| format!("+    tracing::debug!(field = \"field_{at}_{line}\", \"read from the forge\");")));
    rows.join("\n")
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
    page.files.push(PullRequestFile { path: MARKDOWN.to_string(), additions: MARKDOWN_TEXT.lines().count() as u64, deletions: 0, status: PullRequestFileStatus::Added });
    page.files.push(PullRequestFile { path: PICTURE.to_string(), additions: 0, deletions: 0, status: PullRequestFileStatus::Modified });
    page.files.push(PullRequestFile { path: ADDED.to_string(), additions: lines, deletions: 0, status: PullRequestFileStatus::Added });
    page.files.extend((0..LARGE).map(|at| PullRequestFile { path: large_path(at), additions: 60, deletions: 40, status: PullRequestFileStatus::Modified }));
    page
}

/// #2214's patches: none for the picture or the long added file, and the large files' after them.
pub fn patches(key: &str) -> Option<PullRequestFilePatches> {
    (key == KEY).then(|| {
        let panel = "@@ -12,7 +12,9 @@ export function PullRequestPanel({ pull }: Props) {\n   const page = usePullRequestPage(pull);\n-  const ready = useReady(pull);\n+  const ready = useReady(pull, {\n+    readAgain: true,\n+  });\n   if (!page) {\n     return <Skeleton />;\n   }";
        let forge = "@@ -40,9 +40,12 @@ impl Forge {\n     /// The pull request's page, as the forge answers it.\n     pub fn page(&self, number: u64) -> Option<Page> {\n-        self.read(number)\n+        // An empty answer is read again before it is believed.\n+        let read = || self.read(number).filter(|page| !page.files.is_empty());\n+        crate::forge_reread::reread_0(|| read().map(|page| page.body))?;\n+        self.read(number)\n     }\n \n     fn read(&self, number: u64) -> Option<Page> {\n         let answer = self.client.get(&format!(\"pulls/{number}\")).ok()?;";
        PullRequestFilePatches { files: vec![patch_of(PANEL, Some(panel.to_string())), patch_of(FORGE, Some(forge.to_string())), patch_of(MARKDOWN, Some(crate::diff::whole_patch(MARKDOWN_TEXT, true))), patch_of(PICTURE, None), patch_of(ADDED, None)]
            .into_iter()
            .chain((0..LARGE).map(|at| patch_of(&large_path(at), Some(large_patch(at)))))
            .collect() }
    })
}

/// A file of #2214 whole at `side`; a file not there is the refusal Fleet gives.
pub fn content(key: &str, path: &str, side: PullRequestSide) -> Option<Result<RepositoryFile, String>> {
    if key != KEY {
        return None;
    }
    Some(match (path, side) {
        (ADDED, PullRequestSide::Head) => Ok(RepositoryFile::Text { text: added_text(), media_type: "text/plain".to_string() }),
        (MARKDOWN, PullRequestSide::Head) => Ok(RepositoryFile::Text { text: MARKDOWN_TEXT.to_string(), media_type: "text/markdown".to_string() }),
        (PICTURE, side) => {
            use base64::Engine as _;
            picture(side)
                .map(|bytes| RepositoryFile::Picture { bytes: base64::engine::general_purpose::STANDARD.encode(bytes), media_type: "image/png".to_string() })
                .ok_or_else(|| "The mock picture could not be drawn".to_string())
        }
        _ => Err(format!("pull request 2214 has no file {path} there")),
    })
}
