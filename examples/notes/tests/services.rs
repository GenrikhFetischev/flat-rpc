#[allow(dead_code)]
#[path = "../generated/services/rpc.rs"]
mod rpc;
#[allow(unused_imports, dead_code)]
#[path = "../generated/services/notes_generated.rs"]
mod schema;
use rpc::RpcError;
use schema::{notes::NoteT, shared::keys::NoteKeyT};
struct Store;

impl rpc::Archive for Store {
    async fn get(&self, _: NoteKeyT) -> Result<NoteT, RpcError> {
        let mut note = NoteT::default();
        note.text = Some("archive".into());
        Ok(note)
    }
}
impl rpc::Notes for Store {
    async fn get(&self, key: NoteKeyT) -> Result<NoteT, RpcError> {
        let mut note = NoteT::default();
        note.text = key.key;
        Ok(note)
    }
    async fn preview(&self, key: NoteKeyT) -> Result<NoteT, RpcError> {
        self.get(key).await
    }
}
#[tokio::test]
async fn shared_keys_select_distinct_handlers() {
    let mut key = NoteKeyT::default();
    key.key = Some("active".into());
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let offset = key.pack(&mut builder);
    builder.finish(offset, None);
    let data = builder.finished_data();
    let active = rpc::dispatch_notes(&Store, "notes.Notes.Get", data)
        .await
        .unwrap();
    let archived = rpc::dispatch_archive(&Store, "notes.Archive.Get", data)
        .await
        .unwrap();
    for (bytes, expected) in [(active, "active"), (archived, "archive")] {
        assert_eq!(
            flatbuffers::root::<schema::notes::Note>(&bytes)
                .unwrap()
                .text(),
            Some(expected)
        );
    }
    assert!(matches!(
        rpc::dispatch_archive(&Store, "notes.Notes.Get", data).await,
        Err(RpcError::UnknownMethod)
    ));
}
