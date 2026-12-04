//! A pull request's page and the writes its comment box makes, through a real
//! Fleet and a scripted forge. Since 23.83.
//!
//! **No forge is called.** `FakeVcs` stands in for `gh`, and a test that says
//! nothing was written says so by counting what the fake was asked to write.

use adapter_traits::{
    CheckRow, CheckStanding, CommitLine, DiffSide as FactSide, FileAt, FileChange, FilePatch, FileSide, Mergeability, Omitted,
    PageFile, PatchedFile, PullRequestPageFacts, PullRequestStanding, PullRequestWrite, ReviewComment, ReviewSaid,
    ReviewStanding, ReviewThreadFacts, Said, ThreadSaid,
};
use api::{PullRequestPanel, Refusal};
use base64::Engine as _;
use ipc::{
    DiffSide, ManifestId, PullRequestCheckState, PullRequestEntry, PullRequestFileStatus, PullRequestMergeable,
    PullRequestReviewState, PullRequestSide, PullRequestVerdict, PullRequestWriteKind, PullReviewComment,
    RepositoryFile, ResolvePullThread, SessionId, WritePullRequest,
};

use fleet_support::pull_requesting::{
    a_fleet, a_session_holding_pull_request_12, code, facts, forge_ran, manifest, passed, the_row,
};

pub(super) fn a_page() -> PullRequestPageFacts {
    PullRequestPageFacts {
        merge_state: adapter_traits::MergeState::Dirty,
        latest_reviews: Default::default(),
        base: "main".into(),
        author: Some("NickMele".into()),
        created_at: Some("2026-10-13T15:13:44Z".into()),
        additions: 12,
        deletions: 3,
        mergeable: Mergeability::Conflicting,
        review: ReviewStanding::ChangesRequested,
        approvals: 1,
        conversation: vec![
            Said::Comment {
                id: "IC_1".into(),
                author: "ada".into(),
                bot: false,
                at: "2026-10-13T15:30:00Z".into(),
                edited_at: Some("2026-10-13T15:45:00Z".into()),
                body: "why?".into(),
            },
            Said::Review {
                id: "PRR_1".into(),
                author: "lint-app".into(),
                bot: true,
                at: "2026-10-13T16:00:00Z".into(),
                edited_at: None,
                verdict: ReviewSaid::ChangesRequested,
                body: String::new(),
            },
        ],
        checks: vec![CheckRow {
            name: "plan".into(),
            standing: CheckStanding::Running,
            seconds: None,
            address: Some("https://forge.invalid/run/1".into()),
        }],
        files: vec![PageFile {
            path: "a.rs".into(),
            additions: 12,
            deletions: 3,
            change: FileChange::Renamed,
        }],
        commits: vec![CommitLine {
            sha: "b42a108".into(),
            headline: "Add a thing".into(),
            author: None,
            at: None,
        }],
        omitted: Omitted::default(),
        head: Some("3f9c1d2e3f9c1d2e3f9c1d2e3f9c1d2e3f9c1d2e".into()),
        body: Some("Takes a draft out.".into()),
        reviewers: Vec::new(),
        threads: vec![
            ReviewThreadFacts {
                id: "PRRT_1".into(),
                path: "a.rs".into(),
                line: Some(4),
                start_line: None,
                side: FactSide::Left,
                resolved: false,
                comments: vec![
                    ThreadSaid {
                        id: "PRRC_1".into(),
                        author: "ada".into(),
                        bot: false,
                        at: "2026-10-15T09:00:00Z".into(),
                        edited_at: Some("2026-10-15T09:10:00Z".into()),
                        body: "why?".into(),
                    },
                    ThreadSaid {
                        id: "PRRC_3".into(),
                        author: "lint-app".into(),
                        bot: true,
                        at: "2026-10-15T09:20:00Z".into(),
                        edited_at: None,
                        body: "unused import".into(),
                    },
                ],
            },
            ReviewThreadFacts {
                id: "PRRT_2".into(),
                path: "b.rs".into(),
                line: None,
                start_line: None,
                side: FactSide::Right,
                resolved: true,
                comments: vec![ThreadSaid {
                    id: "PRRC_2".into(),
                    author: "ghost".into(),
                    bot: false,
                    at: "2026-10-15T09:30:00Z".into(),
                    edited_at: None,
                    body: "done".into(),
                }],
            },
        ],
    }
}

fn writing(kind: PullRequestWriteKind, body: Option<&str>) -> WritePullRequest {
    WritePullRequest {
        pull_request: 12,
        kind,
        body: body.map(str::to_string),
        comments: Vec::new(),
        commit: None,
        session_id: None,
    }
}

#[tokio::test]
async fn the_page_is_the_forges_in_the_wires_words() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let page = fleet.get_pull_request_detail(id, 12).await.expect("read");
    assert_eq!(page.mergeable, PullRequestMergeable::Conflicting);
    assert_eq!(page.merge_state, ipc::PullRequestMergeState::Dirty);
    assert_eq!(page.review, PullRequestReviewState::ChangesRequested);
    assert_eq!(page.checks[0].state, PullRequestCheckState::Running);
    assert_eq!(page.files[0].status, PullRequestFileStatus::Renamed);
    assert_eq!(page.commits[0].sha, "b42a108");
    assert!(matches!(
        &page.conversation[1],
        PullRequestEntry::Review { verdict: PullRequestVerdict::ChangesRequested, body, .. }
            if body.is_empty()
    ));
}

#[tokio::test]
async fn each_thing_said_carries_its_id_its_edit_and_whether_an_app_said_it() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let page = fleet.get_pull_request_detail(id, 12).await.expect("read");
    assert!(matches!(
        &page.conversation[0],
        PullRequestEntry::Comment { id, bot: false, edited_at: Some(at), .. }
            if id == "IC_1" && at == "2026-10-13T15:45:00Z"
    ));
    assert!(matches!(
        &page.conversation[1],
        PullRequestEntry::Review { id, bot: true, edited_at: None, .. } if id == "PRR_1"
    ));
    let (edited, by_an_app) = (&page.threads[0].comments[0], &page.threads[0].comments[1]);
    assert_eq!((edited.id.as_str(), edited.bot), ("PRRC_1", false));
    assert_eq!(edited.edited_at.as_deref(), Some("2026-10-15T09:10:00Z"));
    assert_eq!((by_an_app.id.as_str(), by_an_app.bot, by_an_app.edited_at.as_deref()), ("PRRC_3", true, None));
}

#[tokio::test]
async fn an_opened_file_is_the_forges_patch_for_it() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet
        .fake_vcs()
        .now_pull_request_file_patch(Some(FilePatch::Patch("@@ -1 +1 @@\n-a\n+b".into())));
    let file = fleet
        .get_pull_request_file(id, 12, "a.rs".into())
        .await
        .expect("read");
    assert_eq!(file.patch.as_deref(), Some("@@ -1 +1 @@\n-a\n+b"));
    assert_eq!(file.said, None);
    assert_eq!(file.path, "a.rs");
}

#[tokio::test]
async fn a_file_with_no_patch_says_so() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet
        .fake_vcs()
        .now_pull_request_file_patch(Some(FilePatch::NoPatch));
    let file = fleet
        .get_pull_request_file(id, 12, "logo.png".into())
        .await
        .expect("an answer");
    assert_eq!(file.patch, None);
    assert!(file.said.expect("a sentence").starts_with("The forge sent no patch"));
}

#[tokio::test]
async fn a_path_the_pull_request_does_not_list_is_refused() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet
        .fake_vcs()
        .now_pull_request_file_patch(Some(FilePatch::NoSuchFile));
    let refused = fleet
        .get_pull_request_file(id, 12, "z.rs".into())
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 422);
    assert_eq!(code(&refused), "fleet.pull_request_file_unknown");
}

#[tokio::test]
async fn a_forge_that_will_not_say_what_a_file_changed_is_a_fault() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let refused = fleet
        .get_pull_request_file(id, 12, "a.rs".into())
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 500);
    assert_eq!(code(&refused), "fleet.pull_request_unreadable");
}

#[tokio::test]
async fn every_file_is_its_patch_or_the_sentence_in_the_forges_order() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_patches(Some(vec![
        PatchedFile { path: "z.rs".into(), patch: Some("@@ -1 +1 @@\n-a\n+b".into()), blob: None },
        PatchedFile { path: "logo.png".into(), patch: None, blob: None },
    ]));
    let read = fleet
        .get_pull_request_patches(id.clone(), 12)
        .await
        .expect("read");
    let paths: Vec<&str> = read.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(paths, ["z.rs", "logo.png"]);
    assert_eq!(read.files[0].patch.as_deref(), Some("@@ -1 +1 @@\n-a\n+b"));
    assert_eq!(read.files[0].said, None);
    assert_eq!((&read.files[0].manifest_id, read.files[0].number), (&id, 12));
    assert_eq!(read.files[1].patch, None);
    fleet
        .fake_vcs()
        .now_pull_request_file_patch(Some(FilePatch::NoPatch));
    let one = fleet
        .get_pull_request_file(id, 12, "logo.png".into())
        .await
        .expect("an answer");
    assert_eq!(read.files[1].said, one.said, "the per-file route's sentence");
}

#[tokio::test]
async fn a_forge_that_will_not_say_what_changed_on_a_pull_request_is_a_fault() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let refused = fleet.get_pull_request_patches(id, 12).await.unwrap_err();
    assert_eq!(refused.status(), 500);
    assert_eq!(code(&refused), "fleet.pull_request_unreadable");
}

/// A file whole at a side, as `get_pull_request_file_content` answers it.
#[tokio::test]
async fn a_file_at_its_head_is_text_with_the_type_its_name_gives() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let vcs = fleet.fake_vcs();
    vcs.now_pull_request_file_at("docs/a.md", FileSide::Head, FileAt::Bytes(b"# a\n".to_vec()));
    vcs.now_pull_request_file_at("src/a.rs", FileSide::Head, FileAt::Bytes(b"fn a() {}\n".to_vec()));
    let markdown = fleet
        .get_pull_request_file_content(id.clone(), 12, "docs/a.md".into(), PullRequestSide::Head)
        .await
        .expect("read");
    assert_eq!(markdown, RepositoryFile::Text { text: "# a\n".into(), media_type: "text/markdown".into() });
    let source = fleet
        .get_pull_request_file_content(id, 12, "src/a.rs".into(), PullRequestSide::Head)
        .await
        .expect("read");
    assert_eq!(source, RepositoryFile::Text { text: "fn a() {}\n".into(), media_type: "text/plain".into() });
}

#[tokio::test]
async fn a_picture_is_its_bytes_in_base64_whatever_they_hold() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let bytes = vec![0x89, b'P', b'N', b'G', 0, 0xff, 0xfe];
    fleet.fake_vcs().now_pull_request_file_at("logo.png", FileSide::Base, FileAt::Bytes(bytes.clone()));
    let read = fleet
        .get_pull_request_file_content(id, 12, "logo.png".into(), PullRequestSide::Base)
        .await
        .expect("read");
    let expected = base64::engine::general_purpose::STANDARD.encode(bytes);
    assert_eq!(read, RepositoryFile::Picture { bytes: expected, media_type: "image/png".into() });
}

#[tokio::test]
async fn a_file_not_at_the_side_asked_is_unknown() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let vcs = fleet.fake_vcs();
    vcs.now_pull_request_file_at("added.rs", FileSide::Base, FileAt::NoSuchFile);
    vcs.now_pull_request_file_at("added.rs", FileSide::Head, FileAt::Bytes(b"x".to_vec()));
    let refused = fleet
        .get_pull_request_file_content(id.clone(), 12, "added.rs".into(), PullRequestSide::Base)
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 422);
    assert_eq!(code(&refused), "fleet.pull_request_file_unknown");
    // The same name at the other side is read: the side is asked for, not guessed.
    fleet
        .get_pull_request_file_content(id, 12, "added.rs".into(), PullRequestSide::Head)
        .await
        .expect("at the head it is there");
}

#[tokio::test]
async fn a_file_that_is_neither_text_nor_a_picture_is_binary() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let vcs = fleet.fake_vcs();
    vcs.now_pull_request_file_at("blob.bin", FileSide::Head, FileAt::Bytes(vec![b'a', 0, b'b']));
    vcs.now_pull_request_file_at("latin.txt", FileSide::Head, FileAt::Bytes(vec![0xe9, b'a']));
    for path in ["blob.bin", "latin.txt"] {
        let refused = fleet
            .get_pull_request_file_content(id.clone(), 12, path.into(), PullRequestSide::Head)
            .await
            .unwrap_err();
        assert_eq!(refused.status(), 422, "{path}");
        assert_eq!(code(&refused), "fleet.pull_request_file_binary", "{path}");
    }
}

#[tokio::test]
async fn a_file_over_eight_mebibytes_is_too_big() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let vcs = fleet.fake_vcs();
    vcs.now_pull_request_file_at("big.txt", FileSide::Head, FileAt::Bytes(vec![b'a'; 8 * 1024 * 1024 + 1]));
    vcs.now_pull_request_file_at("most.txt", FileSide::Head, FileAt::Bytes(vec![b'a'; 8 * 1024 * 1024]));
    let refused = fleet
        .get_pull_request_file_content(id.clone(), 12, "big.txt".into(), PullRequestSide::Head)
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 422);
    assert_eq!(code(&refused), "fleet.pull_request_file_too_big");
    fleet
        .get_pull_request_file_content(id, 12, "most.txt".into(), PullRequestSide::Head)
        .await
        .expect("8 MiB is read");
}

#[tokio::test]
async fn a_forge_that_will_not_give_a_file_is_a_fault() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let refused = fleet
        .get_pull_request_file_content(id, 12, "a.rs".into(), PullRequestSide::Head)
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 500);
    assert_eq!(code(&refused), "fleet.pull_request_unreadable");
}

/// One commit's files in the shape the whole pull request's take, so the Files tab draws either.
#[tokio::test]
async fn one_commits_files_are_each_its_patch_or_the_sentence_in_the_forges_order() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_commit_patches(
        "b42a108",
        vec![
            PatchedFile { path: "z.rs".into(), patch: Some("@@ -1 +1 @@\n-a\n+b".into()), blob: Some("b1".into()) },
            PatchedFile { path: "logo.png".into(), patch: None, blob: None },
        ],
    );

    let patches = fleet.get_pull_request_commit_patches(id.clone(), 12, "b42a108".into()).await.expect("read");

    let read: Vec<(&str, Option<&str>, bool)> =
        patches.files.iter().map(|it| (it.path.as_str(), it.patch.as_deref(), it.said.is_some())).collect();
    assert_eq!(read, [("z.rs", Some("@@ -1 +1 @@\n-a\n+b"), false), ("logo.png", None, true)]);
    assert_eq!((patches.files[0].number, patches.files[0].blob.as_deref()), (12, Some("b1")));
}

#[tokio::test]
async fn a_commit_the_forge_will_not_read_is_a_fault_and_a_name_that_is_no_commit_is_refused() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);

    let silent = fleet.get_pull_request_commit_patches(id.clone(), 12, "b42a108".into()).await.unwrap_err();
    assert!(matches!(silent, Refusal::Fault(_)), "{silent:?}");
    assert_eq!(code(&silent), "fleet.pull_request_unreadable");

    for named in ["main", "b42a", "../../x"] {
        let refused = fleet.get_pull_request_commit_patches(id.clone(), 12, named.into()).await.unwrap_err();
        assert!(matches!(refused, Refusal::Unacceptable(_)), "{named}: {refused:?}");
        assert_eq!(code(&refused), "fleet.pull_request_commit_invalid", "{named}");
    }
}

#[tokio::test]
async fn a_forge_that_says_why_it_would_not_show_the_page_has_its_sentence_in_the_refusal() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page_said(Some("Access refused. Run `gh auth refresh`.".into()));
    let refused = fleet.get_pull_request_detail(id, 12).await.unwrap_err();
    assert_eq!(refused.status(), 500);
    assert_eq!(code(&refused), "fleet.pull_request_unreadable");
    assert_eq!(refused.error().message, "Access refused. Run `gh auth refresh`.");
}

#[tokio::test]
async fn a_forge_that_will_not_say_is_a_fault() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    let refused = fleet.get_pull_request_detail(id, 12).await.unwrap_err();
    assert_eq!(refused.status(), 500);
    assert_eq!(code(&refused), "fleet.pull_request_unreadable");
}

#[tokio::test]
async fn a_blank_comment_or_request_is_refused_before_the_forge() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    for write in [
        writing(PullRequestWriteKind::Comment, None),
        writing(PullRequestWriteKind::Comment, Some("  \n")),
        writing(PullRequestWriteKind::RequestChanges, Some("")),
    ] {
        let refused = fleet.write_pull_request(id.clone(), write).await.unwrap_err();
        assert_eq!(refused.status(), 422);
        assert_eq!(code(&refused), "fleet.pull_request_write_blank");
    }
    assert!(fleet.fake_vcs().pull_request_writes().is_empty());
}

#[tokio::test]
async fn a_session_the_ledger_does_not_know_is_refused_with_nothing_written() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let mut write = writing(PullRequestWriteKind::Approve, None);
    write.session_id = Some(SessionId::carried("nobody"));
    let refused = fleet.write_pull_request(id, write).await.unwrap_err();
    assert_eq!(refused.status(), 422);
    assert_eq!(code(&refused), "fleet.session_unknown");
    assert!(fleet.fake_vcs().pull_request_writes().is_empty());
}

#[tokio::test]
async fn a_write_reaches_the_forge_and_answers_the_page_read_again() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let page = fleet
        .write_pull_request(id, writing(PullRequestWriteKind::Comment, Some("looks right")))
        .await
        .expect("written");
    assert_eq!(page.number, 12);
    assert_eq!(
        fleet.fake_vcs().pull_request_writes(),
        [("12".to_string(), PullRequestWrite::Comment { body: "looks right".into() })]
    );
}

#[tokio::test]
async fn the_forges_refusal_is_a_conflict_in_its_own_words() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    fleet
        .fake_vcs()
        .write_on_pull_request_refuses("cannot approve your own pull request");
    let refused = fleet
        .write_pull_request(id, writing(PullRequestWriteKind::Approve, None))
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 409);
    assert_eq!(code(&refused), "fleet.pull_request_write_refused");
    assert!(refused.error().message.contains("your own pull request"));
}

#[tokio::test]
async fn a_write_lets_the_ledger_follow_the_forge() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    a_session_holding_pull_request_12(&fleet, "s1").await;
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    fleet
        .fake_vcs()
        .now_pull_request(Some(facts(PullRequestStanding::Open)));
    forge_ran(&fleet, passed());
    let mut write = writing(PullRequestWriteKind::Approve, Some("ship it"));
    write.session_id = Some(SessionId::carried("s1"));
    fleet.write_pull_request(id, write).await.expect("written");
    let row = the_row(&fleet, "s1", "pr").await;
    assert_eq!(row.detail.get("title").map(String::as_str), Some("Take a draft out"));
    assert_eq!(row.detail.get("checks").map(String::as_str), Some("passed"));
}

fn a_line_comment() -> PullReviewComment {
    PullReviewComment::Line {
        path: "a.rs".into(),
        line: 4,
        side: DiffSide::Left,
        body: "why?".into(),
        start_line: None,
    }
}

#[tokio::test]
async fn the_page_carries_the_head_the_description_and_the_threads() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let page = fleet.get_pull_request_detail(id, 12).await.expect("read");
    assert_eq!(page.head.as_deref(), Some("3f9c1d2e3f9c1d2e3f9c1d2e3f9c1d2e3f9c1d2e"));
    assert_eq!(page.body.as_deref(), Some("Takes a draft out."));
    assert_eq!(page.threads.len(), 2);
    let (open, resolved) = (&page.threads[0], &page.threads[1]);
    assert_eq!((open.line, open.side, open.resolved), (Some(4), DiffSide::Left, false));
    assert_eq!(open.comments[0].author, "ada");
    assert_eq!((resolved.line, resolved.side, resolved.resolved), (None, DiffSide::Right, true));
}

#[tokio::test]
async fn a_review_with_comments_reaches_the_forge_as_one_review_at_the_commit_read() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let reply = PullReviewComment::Reply {
        thread: "PRRT_1".into(),
        body: "because".into(),
    };
    let mut write = writing(PullRequestWriteKind::RequestChanges, Some("see the lines"));
    write.comments = vec![a_line_comment(), reply];
    write.commit = Some("c0ffee".into());
    fleet.write_pull_request(id, write).await.expect("written");
    assert_eq!(
        fleet.fake_vcs().pull_request_writes(),
        [(
            "12".to_string(),
            PullRequestWrite::Review {
                verdict: ReviewSaid::ChangesRequested,
                body: Some("see the lines".into()),
                comments: vec![
                    ReviewComment::Line {
                        path: "a.rs".into(),
                        line: 4,
                        side: FactSide::Left,
                        body: "why?".into(),
                        start_line: None,
                    },
                    ReviewComment::Reply {
                        thread: "PRRT_1".into(),
                        body: "because".into()
                    },
                ],
                commit: Some("c0ffee".into()),
            }
        )],
        "one write, not a comment for each"
    );
}

#[tokio::test]
async fn a_blank_body_is_taken_only_where_comments_come_with_it() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    for kind in [PullRequestWriteKind::Comment, PullRequestWriteKind::RequestChanges] {
        let refused = fleet
            .write_pull_request(id.clone(), writing(kind, Some(" ")))
            .await
            .unwrap_err();
        assert_eq!(code(&refused), "fleet.pull_request_write_blank");
    }
    assert!(fleet.fake_vcs().pull_request_writes().is_empty());
    for kind in [
        PullRequestWriteKind::Comment,
        PullRequestWriteKind::Approve,
        PullRequestWriteKind::RequestChanges,
    ] {
        let mut write = writing(kind, None);
        write.comments = vec![a_line_comment()];
        fleet.write_pull_request(id.clone(), write).await.expect("written");
    }
    let writes = fleet.fake_vcs().pull_request_writes();
    assert_eq!(writes.len(), 3);
    assert!(writes.iter().all(|(_, write)| matches!(write, PullRequestWrite::Review { body: None, .. })));
}

#[tokio::test]
async fn a_review_the_forge_refuses_is_a_conflict_in_its_own_words() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    fleet
        .fake_vcs()
        .write_on_pull_request_refuses("Line must be part of the diff");
    let mut write = writing(PullRequestWriteKind::Comment, None);
    write.comments = vec![a_line_comment()];
    let refused = fleet.write_pull_request(id, write).await.unwrap_err();
    assert_eq!(refused.status(), 409);
    assert_eq!(code(&refused), "fleet.pull_request_write_refused");
    assert!(refused.error().message.contains("part of the diff"));
}

#[tokio::test]
async fn a_thread_is_resolved_and_opened_again_as_the_forge_holds_it() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    for resolved in [true, false] {
        let answered = fleet
            .resolve_review_thread(id.clone(), ResolvePullThread { thread: "PRRT_1".into(), resolved })
            .await
            .expect("taken");
        assert_eq!((answered.thread.as_str(), answered.resolved), ("PRRT_1", resolved));
    }
    assert_eq!(
        fleet.fake_vcs().review_thread_resolutions(),
        [("PRRT_1".to_string(), true), ("PRRT_1".to_string(), false)]
    );
}

#[tokio::test]
async fn a_thread_the_forge_will_not_resolve_is_a_conflict_in_its_own_words() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet
        .fake_vcs()
        .resolving_a_thread_refuses("Resource not accessible by personal access token");
    let refused = fleet
        .resolve_review_thread(id, ResolvePullThread { thread: "PRRT_1".into(), resolved: true })
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 409);
    assert_eq!(code(&refused), "fleet.review_thread_refused");
    assert!(refused.error().message.contains("not accessible"));
}

#[tokio::test]
async fn a_thread_of_a_repository_fleet_does_not_serve_is_refused_before_the_forge() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let refused = fleet
        .resolve_review_thread(
            ManifestId::carried("01NOSUCHMANIFEST"),
            ResolvePullThread { thread: "PRRT_1".into(), resolved: true },
        )
        .await
        .unwrap_err();
    assert_eq!(refused.status(), 422);
    assert!(fleet.fake_vcs().review_thread_resolutions().is_empty());
}

#[tokio::test]
async fn a_blank_line_file_or_reply_comment_is_refused_before_the_forge() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let blanks = [
        PullReviewComment::Line { path: "a.rs".into(), line: 4, side: DiffSide::Left, body: " ".into(), start_line: None },
        PullReviewComment::File { path: "a.rs".into(), body: String::new() },
        PullReviewComment::Reply { thread: "PRRT_1".into(), body: "\n".into() },
    ];
    for blank in blanks {
        let mut write = writing(PullRequestWriteKind::Approve, None);
        // One good comment beside it: a review with a blank one in it is not posted at all.
        write.comments = vec![a_line_comment(), blank];
        let refused = fleet.write_pull_request(id.clone(), write).await.unwrap_err();
        assert_eq!(code(&refused), "fleet.pull_request_write_blank");
    }
    assert!(fleet.fake_vcs().pull_request_writes().is_empty());
}

fn a_range(start_line: u64, line: u64) -> PullReviewComment {
    PullReviewComment::Line {
        path: "a.rs".into(),
        line,
        side: DiffSide::Right,
        body: "these lines".into(),
        start_line: Some(start_line),
    }
}

#[tokio::test]
async fn a_ranged_line_comment_reaches_the_forge_as_its_range() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let mut write = writing(PullRequestWriteKind::Comment, None);
    write.comments = vec![a_range(2, 6)];
    fleet.write_pull_request(id, write).await.expect("written");
    let writes = fleet.fake_vcs().pull_request_writes();
    let [(_, PullRequestWrite::Review { comments, .. })] = writes.as_slice() else { panic!("one review: {writes:?}") };
    assert_eq!(
        comments,
        &[ReviewComment::Line {
            path: "a.rs".into(),
            line: 6,
            side: FactSide::Right,
            body: "these lines".into(),
            start_line: Some(2),
        }]
    );
}

#[tokio::test]
async fn a_range_that_starts_after_its_line_is_refused_before_the_forge() {
    let home = fleet::test_support::tmp::TempDir::new();
    let fleet = a_fleet(&home);
    let (id, _) = manifest(&fleet);
    fleet.fake_vcs().now_pull_request_page(Some(a_page()));
    let mut write = writing(PullRequestWriteKind::Comment, None);
    write.comments = vec![a_line_comment(), a_range(7, 6)];
    let refused = fleet.write_pull_request(id, write).await.unwrap_err();
    assert_eq!((refused.status(), code(&refused)), (422, "fleet.pull_request_range_backwards"));
    assert!(fleet.fake_vcs().pull_request_writes().is_empty());
}
