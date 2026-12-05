//! A note of a verdict says whether he made it with Request change; one from before the field reads as a Comment.

use crate::{ItemNote, NoteOn};

#[test]
fn a_request_round_trips_and_a_note_without_the_field_is_a_comment_that_writes_none() {
    let request = ItemNote { text: "Name the types".into(), on: Some(NoteOn { quote: "list".into(), block: "changes".into() }), request: true };
    let written = crate::encode(&request).expect("encodes");
    assert!(written.contains(r#""request":true"#), "{written}");
    assert_eq!(crate::decode::<ItemNote>("ItemNote", written.as_bytes()).expect("decodes"), request);

    let old = crate::decode::<ItemNote>("ItemNote", br#"{"text":"Shorter","on":{"quote":"why","block":"b2"}}"#).expect("an older note reads");
    assert!(!old.request, "a note without the field is a Comment");
    assert!(!crate::encode(&old).expect("encodes").contains("request"), "a Comment writes no `request`");
}
