//! Browser conformance listener. Each client gets a separate ordering barrier.
#[path = "../generated/crud/crud_generated.rs"]
mod crud;
#[path = "../generated/crud/rpc.rs"]
mod crud_rpc;
#[path = "websocket/notebook.rs"]
mod notebook;
#[path = "../generated/schema_generated.rs"]
mod original;
#[path = "../generated/rpc.rs"]
mod rpc;
mod schema {
    pub use crate::{crud::notebook, original::notes};
}
use flat_rpc_server::{Extensions, Server};
use flat_rpc_websocket::{accept_server, ErrorResponse, Request, Response};
use rpc::{Notes, RpcError};
use schema::notes::{NoteKeyT, NoteStatusT, NoteT};
use std::cell::Cell;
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
            let shared = notebook::Book::default();
            loop {
                let (stream, peer) = listener.accept().await?;
                let origin = origin.clone();
                let book = notebook::Book {
                    notes: shared.notes.clone(),
                    ..Default::default()
                };
                tokio::task::spawn_local(async move {
                    let store = Store::default();
                    let policy = |request: &Request, response: Response| {
                        // Fixed fixture cookies stand in for host-validated sessions.
                        let cookie = request
                            .headers()
                            .get("cookie")
                            .and_then(|v| v.to_str().ok());
                        book.writer.set(cookie == Some("demo=writer"));
                        book.drop_reply
                            .set(request.uri().path() == "/drop-create-reply");
                        if matches!(cookie, Some("demo=writer" | "demo=reader"))
                            && request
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
                    let server = Server::builder()
                        .service(rpc::notes_service(&store))
                        .service(crud_rpc::notebook_service(&book))
                        .layer(|ctx| book.authorize(ctx))
                        .build()
                        .unwrap();
                    let mut connection = Extensions::default();
                    connection.insert(peer);
                    let session = accept_server(stream, policy, &server, connection);
                    // Drop the socket after committing, before any reply can be sent.
                    tokio::select! {
                        _ = session => {},
                        _ = book.committed.notified() => {},
                    }
                });
            }
        })
        .await
}
