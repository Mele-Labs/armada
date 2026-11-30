//! `SessionBranchPatch` leaves `cut` out where Fleet cut nothing, and an answer from a Fleet that did
//! not have `cut` still reads, as not cut.

use crate::{decode, encode, SessionBranchPatch};

#[test]
fn a_branch_patch_with_and_without_cut_round_trips() {
    let whole = SessionBranchPatch { branch: "armada/a-job".into(), patch: "diff --git a/x b/x\n".into(), cut: false };
    let json = encode(&whole).unwrap();
    assert_eq!(json, r#"{"branch":"armada/a-job","patch":"diff --git a/x b/x\n"}"#, "cut is left out where nothing was cut");
    assert_eq!(decode::<SessionBranchPatch>("a branch patch", json.as_bytes()).unwrap(), whole);

    let cut = SessionBranchPatch { cut: true, ..whole };
    let json = encode(&cut).unwrap();
    assert!(json.ends_with(r#","cut":true}"#), "{json}");
    assert_eq!(decode::<SessionBranchPatch>("a branch patch", json.as_bytes()).unwrap(), cut);
}

#[test]
fn an_older_answer_without_cut_reads_as_not_cut() {
    let older = br#"{"branch":"armada/a-job","patch":""}"#;
    let found = decode::<SessionBranchPatch>("a branch patch", older).unwrap();
    assert_eq!(found, SessionBranchPatch { branch: "armada/a-job".into(), ..SessionBranchPatch::default() });
    assert!(!found.cut);
}
