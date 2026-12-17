mod rpc {
    include!(concat!(env!("OUT_DIR"), "/rpc.rs"));
}
mod schema {
    include!(concat!(env!("OUT_DIR"), "/schema_generated.rs"));
}

use rpc::{Notes, RpcError};
use schema::notes::{NoteKeyT, NoteStatusT, NoteT};
use std::io::{Read, Write};

struct Store;

impl Notes for Store {
    async fn get(
        &self,
        _: &flat_rpc_server::CallContext,
        request: NoteKeyT,
    ) -> Result<NoteT, RpcError> {
        if request.key.as_deref() != Some("hello") {
            return Err(RpcError::Application(1000, "missing note".into()));
        }
        let mut note = NoteT::default();
        note.key = request.key;
        note.text = Some("Hello from Rust".into());
        Ok(note)
    }

    async fn exists(
        &self,
        _: &flat_rpc_server::CallContext,
        request: NoteKeyT,
    ) -> Result<NoteStatusT, RpcError> {
        let mut status = NoteStatusT::default();
        status.exists = request.key.as_deref() == Some("hello");
        Ok(status)
    }
}

// One process per call keeps the fixture independent of any wire envelope.
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::io::Result<()> {
    let route = std::env::args().nth(1).unwrap_or_default();
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes)?;
    let server = flat_rpc_server::Server::builder()
        .service(rpc::notes_service(&Store))
        .build()
        .unwrap();
    let ctx = flat_rpc_server::CallContext::new(
        1,
        route,
        Default::default(),
        std::time::Instant::now() + server.limits().timeout,
    );
    match server.router().dispatch(ctx, &bytes).await {
        Ok(response) => std::io::stdout().write_all(&response),
        Err(error) => {
            eprintln!(
                "{}",
                match error {
                    RpcError::Application(_, message) => message,
                    RpcError::Internal => "internal error".into(),
                    RpcError::InvalidRequest => "invalid request".into(),
                    RpcError::UnknownMethod => "unknown method".into(),
                }
            );
            std::process::exit(1)
        }
    }
}
