// Fixed offsets and literal prefixes are independent of the fixture writer.
#[path = "../generated/schema_generated.rs"]
mod schema;
use schema::notes::{Note, NoteKey, NoteStatus};

#[test]
fn notes_frames_have_aligned_requests_and_route_free_replies() {
    let get = include_bytes!("../../../protocol/fixtures/get.bin");
    assert_eq!(&get[..24], b"\x01\x01\x0f\x00\x01\0\0\0notes.Notes.Get\0");
    assert_eq!(
        flatbuffers::root::<NoteKey>(&get[24..]).unwrap().key(),
        Some("hello")
    );

    let note = include_bytes!("../../../protocol/fixtures/note.bin");
    assert_eq!(&note[..8], b"\x01\x02\0\0\x01\0\0\0");
    let reply = flatbuffers::root::<Note>(&note[8..]).unwrap();
    assert_eq!(reply.key(), Some("hello"));
    assert_eq!(reply.text(), Some("Hello from Rust"));

    let exists = include_bytes!("../../../protocol/fixtures/exists.bin");
    assert_eq!(&exists[..8], b"\x01\x02\0\0\x02\0\0\0");
    assert!(flatbuffers::root::<NoteStatus>(&exists[8..])
        .unwrap()
        .exists());
}

#[allow(dead_code, unused_imports)]
#[path = "../generated/errors_generated.rs"]
mod errors;

#[test]
fn application_error_preserves_structured_fields() {
    let bytes = include_bytes!("../../../protocol/fixtures/error.bin");
    assert_eq!(&bytes[..8], b"\x01\x03\0\0\x03\0\0\0");
    let error = errors::root_as_rpc_error(&bytes[8..]).unwrap();
    assert_eq!(error.code(), 1000);
    assert_eq!(error.message(), Some("missing note"));
    assert_eq!(error.retry_after_ms(), 0);
    let key = flatbuffers::root::<NoteKey>(error.details().unwrap().bytes()).unwrap();
    assert_eq!(key.key(), Some("absent"));
}

#[test]
fn error_message_mutation_targets_verified_utf8() {
    let mut bytes = *include_bytes!("../../../protocol/fixtures/error.bin");
    assert_eq!(bytes[80], b'm');
    bytes[80] = 0xff;
    assert!(errors::root_as_rpc_error(&bytes[8..]).is_err());
}
