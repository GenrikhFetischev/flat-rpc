#[allow(unused_imports, dead_code, mismatched_lifetime_syntaxes)]
pub mod schema {
    include!(concat!(env!("OUT_DIR"), "/schema_generated.rs"));
}
include!(concat!(env!("OUT_DIR"), "/rpc.rs"));

#[cfg(feature = "both")]
mod tests {
    use super::*;
    use schema::notes::*;
    struct Store;
    impl Notes for Store {
        async fn get(&self, _: &rpc::CallContext, key: NoteKeyT) -> Result<NoteT, RpcError> {
            let mut note = NoteT::default();
            note.key = key.key;
            Ok(note)
        }
        async fn exists(
            &self,
            _: &rpc::CallContext,
            key: NoteKeyT,
        ) -> Result<NoteStatusT, RpcError> {
            let mut status = NoteStatusT::default();
            status.exists = key.key.as_deref() == Some("one");
            Ok(status)
        }
    }
    #[tokio::test]
    async fn round_trip() {
        let server = rpc::Server::builder()
            .service(notes_service(&Store))
            .build()
            .unwrap();
        let (connection, driver) = rpc::Connection::builder().build().unwrap();
        let calls = async {
            let mut key = NoteKeyT::default();
            key.key = Some("one".into());
            let client = Client::new(connection.clone());
            let (note, exists) = tokio::join!(
                client
                    .notes()
                    .get(&key)
                    .timeout(std::time::Duration::from_secs(3)),
                client.notes().exists(&key)
            );
            assert_eq!(note.unwrap().key, key.key);
            assert!(exists.unwrap().exists);
            assert!(
                NotesClient::new(connection.clone())
                    .exists(key)
                    .await
                    .unwrap()
                    .exists
            );
            connection.close().await;
        };
        let (_, result) = tokio::join!(calls, rpc::in_memory::serve(driver, &server));
        result.unwrap();
    }

    #[tokio::test]
    async fn rejects_noncanonical_boolean() {
        let service = rpc::Service::new("notes.Notes", async |_, _| {
            let mut builder = flatbuffers::FlatBufferBuilder::new();
            let mut status = NoteStatusT::default();
            status.exists = true;
            let offset = status.pack(&mut builder);
            builder.finish(offset, None);
            let mut bytes = builder.finished_data().to_vec();
            *bytes.last_mut().unwrap() = 2;
            Ok(bytes)
        });
        let server = rpc::Server::builder().service(service).build().unwrap();
        let (connection, driver) = rpc::Connection::builder().build().unwrap();
        let calls = async {
            let reply = Client::new(connection.clone())
                .notes()
                .exists(NoteKeyT::default())
                .await;
            assert!(
                matches!(reply, Err(rpc::ClientError::InvalidResponse)),
                "{reply:?}"
            );
            connection.close().await;
        };
        let (_, result) = tokio::join!(calls, rpc::in_memory::serve(driver, &server));
        result.unwrap();
    }
}
