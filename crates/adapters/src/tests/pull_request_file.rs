//! How a pull request's file is asked for and how a refusal is read. The forge is never called:
//! what is under test is the endpoint a name becomes, the commit a side picks, and which
//! failure is the file's absence.

use adapter_traits::FileSide;

use crate::pull_request_file::{absent, commit_at, contents_endpoint};

#[test]
fn each_segment_of_a_path_is_percent_encoded_and_the_slashes_stay() {
    assert_eq!(
        contents_endpoint("docs/a b/c#d?.md").as_deref(),
        Some("repos/{owner}/{repo}/contents/docs/a%20b/c%23d%3F.md")
    );
    assert_eq!(
        contents_endpoint("crates/ipc/src/lib.rs").as_deref(),
        Some("repos/{owner}/{repo}/contents/crates/ipc/src/lib.rs")
    );
    assert_eq!(contents_endpoint("é.png").as_deref(), Some("repos/{owner}/{repo}/contents/%C3%A9.png"));
}

#[test]
fn a_name_no_file_has_is_no_endpoint() {
    for path in ["", "/a", "a//b", "a/", "../a", "a/../b", "./a"] {
        assert_eq!(contents_endpoint(path), None, "{path:?}");
    }
}

#[test]
fn a_side_picks_its_commit_off_the_two_lines_jq_prints() {
    let printed = "aaaa1111\nbbbb2222\n";
    assert_eq!(commit_at(printed, FileSide::Head).as_deref(), Some("aaaa1111"));
    assert_eq!(commit_at(printed, FileSide::Base).as_deref(), Some("bbbb2222"));
}

#[test]
fn a_commit_that_is_not_hex_or_is_missing_is_none() {
    assert_eq!(commit_at("aaaa1111\n", FileSide::Base), None);
    assert_eq!(commit_at("aaaa1111\nnot a sha\n", FileSide::Base), None);
    assert_eq!(commit_at("\n\n", FileSide::Head), None);
    assert_eq!(commit_at("", FileSide::Head), None);
}

#[test]
fn only_a_404_is_the_files_absence() {
    assert!(absent("gh: Not Found (HTTP 404)"));
    assert!(!absent("gh: Bad credentials (HTTP 401)"));
    assert!(!absent("gh: Server Error (HTTP 502)"));
    assert!(!absent(""));
}
