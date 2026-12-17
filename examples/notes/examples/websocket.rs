//! Browser conformance listener. Each client gets a separate ordering barrier.
#[path = "../generated/rpc.rs"]
mod rpc;
#[path = "../generated/schema_generated.rs"]
mod schema;
use flat_rpc_server::{Extensions, Failure, Server, Service};
use flat_rpc_websocket::{accept_server, ErrorResponse, Request, Response};
use rpc::{Notes, RpcError};
use schema::notes::{NoteKeyT, NoteStatusT, NoteT};
use std::{cell::Cell, rc::Rc};
use tokio::{net::TcpListener, sync::Notify, task::LocalSet};

#[derive(Default)]
struct Store {
    first_get_started: Cell<bool>,
    exists_finished: Notify,
}

impl Notes for Store {
    async fn get(
        &self,
        _: &flat_rpc_server::CallContext,
        key: NoteKeyT,
    ) -> Result<NoteT, RpcError> {
        if !self.first_get_started.replace(true) {
            self.exists_finished.notified().await;
        }
        if key.key.as_deref() != Some("hello") {
            return Err(RpcError::Application(1000, "missing note".into()));
        }
        let mut note = NoteT::default();
        note.key = key.key;
        note.text = Some("Hello from Rust".into());
        Ok(note)
    }

    async fn exists(
        &self,
        _: &flat_rpc_server::CallContext,
        key: NoteKeyT,
    ) -> Result<NoteStatusT, RpcError> {
        let mut status = NoteStatusT::default();
        status.exists = key.key.as_deref() == Some("hello");
        self.exists_finished.notify_one();
        Ok(status)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let origin = std::env::args().nth(1).expect("expected browser origin");
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    println!("{addr}");
    LocalSet::new()
        .run_until(async {
            let writes = Rc::new(Cell::new(0u32));
            loop {
                let (stream, peer) = listener.accept().await?;
                let origin = origin.clone();
                let writes = writes.clone();
                tokio::task::spawn_local(async move {
                    let store = Store::default();
                    let policy = move |request: &Request, response: Response| {
                        if request
                            .headers()
                            .get("origin")
                            .is_some_and(|v| v == origin.as_str())
                        {
                            Ok(response)
                        } else {
                            let mut denied = ErrorResponse::new(None);
                            *denied.status_mut() = 403.try_into().unwrap();
                            Err(denied)
                        }
                    };
                    let committed = Notify::new();
                    let counter = Service::new("test.Counter", async |ctx, data| {
                        let route = ctx.route();
                        if !matches!(route, "test.Counter.Write" | "test.Counter.Read") {
                            return Err(Failure::UnknownMethod);
                        }
                        flatbuffers::root::<schema::notes::NoteKey>(data)
                            .map_err(|_| Failure::InvalidRequest)?;
                        if route == "test.Counter.Write" {
                            writes.set(writes.get() + 1);
                            committed.notify_one();
                            return std::future::pending().await;
                        }
                        let mut result = NoteT::default();
                        result.text = Some(writes.get().to_string());
                        let mut builder = flatbuffers::FlatBufferBuilder::new();
                        let offset = result.pack(&mut builder);
                        builder.finish(offset, None);
                        return Ok(builder.finished_data().to_vec());
                    });
                    let server = Server::builder()
                        .service(rpc::notes_service(&store))
                        .service(counter)
                        .build()
                        .unwrap();
                    let mut connection = Extensions::default();
                    connection.insert(peer);
                    let session = accept_server(stream, policy, &server, connection);
                    // Drop the socket after committing, before any reply can be sent.
                    tokio::select! {
                        _ = session => {},
                        _ = committed.notified() => {},
                    }
                });
            }
        })
        .await
}
