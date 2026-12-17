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
    async fn get(&self, _: &flat_rpc_server::CallContext, _: NoteKeyT) -> Result<NoteT, RpcError> {
        let mut note = NoteT::default();
        note.text = Some("archive".into());
        Ok(note)
    }
}
impl rpc::Notes for Store {
    async fn get(
        &self,
        _: &flat_rpc_server::CallContext,
        key: NoteKeyT,
    ) -> Result<NoteT, RpcError> {
        let mut note = NoteT::default();
        note.text = key.key;
        Ok(note)
    }
    async fn preview(
        &self,
        _: &flat_rpc_server::CallContext,
        key: NoteKeyT,
    ) -> Result<NoteKeyT, RpcError> {
        Ok(key)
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
    let server = flat_rpc_server::Server::builder()
        .service(rpc::notes_service(&Store))
        .service(rpc::archive_service(&Store))
        .build()
        .unwrap();
    let ctx = |id, route: &str| {
        flat_rpc_server::CallContext::new(
            id,
            route,
            Default::default(),
            std::time::Instant::now() + server.limits().timeout,
        )
    };
    let active = server
        .router()
        .dispatch(ctx(1, "notes.Notes.Get"), data)
        .await
        .unwrap();
    let archived = server
        .router()
        .dispatch(ctx(2, "notes.Archive.Get"), data)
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
        server
            .router()
            .dispatch(ctx(3, "notes.Archive.Other"), data)
            .await,
        Err(RpcError::UnknownMethod)
    ));
}
