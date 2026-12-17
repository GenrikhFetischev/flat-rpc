mod rpc {
    // Bindings must still resolve both runtime crates when local names shadow them.
    mod flat_rpc_server {}
    mod flatbuffers {}
    include!("../generated/rpc.rs");
}
#[path = "../generated/schema_generated.rs"]
mod schema;
use flat_rpc_server::{CallContext, Extensions, Failure, Server};
use schema::notes::{NoteKeyT, NoteStatusT, NoteT};
use std::{
    rc::Rc,
    time::{Duration, Instant},
};

struct Identity(String);
struct Store {
    barrier: tokio::sync::Barrier,
    calls: std::cell::Cell<usize>,
}
impl Store {
    fn new() -> Self {
        Self {
            barrier: tokio::sync::Barrier::new(2),
            calls: Default::default(),
        }
    }
}

impl rpc::Notes for Store {
    async fn get(&self, ctx: &CallContext, _: NoteKeyT) -> Result<NoteT, Failure> {
        self.calls.set(self.calls.get() + 1);
        if ctx.extensions().get::<Identity>().is_none() {
            return Err(Failure::Internal);
        }
        self.barrier.wait().await;
        assert_eq!(ctx.route(), "notes.Notes.Get");
        assert!(!ctx.cancellation().is_cancelled());
        let mut note = NoteT::default();
        note.text = Some(ctx.extensions().get::<Identity>().unwrap().0.clone());
        Ok(note)
    }

    async fn exists(&self, _: &CallContext, _: NoteKeyT) -> Result<NoteStatusT, Failure> {
        panic!("unexpected Exists")
    }
}

#[tokio::test]
async fn same_id_on_two_connections_keeps_typed_identity_local() {
    let store = Store::new();
    let server = Server::builder()
        .service(rpc::notes_service(&store))
        .layer(|ctx| {
            assert_eq!(ctx.id(), 1);
            let name = *ctx.connection().get::<&str>().unwrap();
            if name == "guest" {
                return Err(Failure::Application(1001, "denied".into()));
            }
            assert!(ctx.extensions().get::<Identity>().is_none());
            ctx.extensions_mut().insert(Identity(name.into()));
            Ok(())
        })
        .build()
        .unwrap();
    let router = server.router();
    let context = |name: &'static str| {
        let mut peer = Extensions::default();
        peer.insert(name);
        CallContext::new(
            1,
            "notes.Notes.Get",
            Rc::new(peer),
            Instant::now() + Duration::from_secs(10),
        )
    };
    assert!(matches!(
        router.dispatch(context("guest"), &[]).await,
        Err(Failure::Application(1001, _))
    ));
    let bytes = &include_bytes!("../../../protocol/fixtures/get.bin")[24..];
    assert!(matches!(
        router.dispatch(context("guest"), bytes).await,
        Err(Failure::Application(1001, _))
    ));
    assert_eq!(store.calls.get(), 0);
    let (a, b) = tokio::join!(
        router.dispatch(context("alice"), bytes),
        router.dispatch(context("bob"), bytes)
    );
    for (reply, expected) in [(a, "alice"), (b, "bob")] {
        assert_eq!(
            flatbuffers::root::<schema::notes::Note>(&reply.unwrap())
                .unwrap()
                .text(),
            Some(expected)
        );
    }
}

#[tokio::test(start_paused = true)]
async fn timeout_cancels_the_call_at_the_advertised_deadline() {
    use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
    use flat_rpc_server::Limits;
    use tokio::sync::mpsc;
    let store = Store::new();
    let (observed, mut contexts) = mpsc::unbounded_channel();
    let timeout = Duration::from_secs(2);
    let server = Server::builder()
        .limits(Limits {
            timeout,
            ..Limits::default()
        })
        .service(rpc::notes_service(&store))
        .layer(|ctx| {
            assert_eq!(ctx.id(), 7);
            assert_eq!(ctx.route(), "notes.Notes.Get");
            assert_eq!(ctx.connection().get::<u32>(), Some(&42));
            ctx.extensions_mut().insert(Identity("timeout".into()));
            observed.send((ctx.deadline(), ctx.cancellation())).unwrap();
            Ok(())
        })
        .build()
        .unwrap();
    let mut peer = Extensions::default();
    peer.insert(42u32);
    let (tx, mut rx) = mpsc::channel(1);
    let (out, mut replies) = mpsc::channel(1);
    let run = server.serve(
        peer,
        async || rx.recv().await,
        async |bytes| out.send(bytes).await.is_ok(),
    );
    let client = async {
        let start = tokio::time::Instant::now();
        tx.send(
            Frame {
                id: 7,
                kind: Kind::Request("notes.Notes.Get"),
                body: &include_bytes!("../../../protocol/fixtures/get.bin")[24..],
            }
            .encode(DEFAULT_LIMIT)
            .unwrap(),
        )
        .await
        .unwrap();
        let (deadline, status) = contexts.recv().await.unwrap();
        assert_eq!(deadline, (start + timeout).into_std());
        assert!(!status.is_cancelled());
        let reply = replies.recv().await.unwrap();
        assert_eq!(
            Frame::decode(&reply, DEFAULT_LIMIT).unwrap().kind,
            Kind::Error
        );
        assert!(status.is_cancelled());
        drop(tx);
    };
    let (result, ()) = tokio::join!(run, client);
    result.unwrap();
}

#[test]
fn duplicate_service_registration_fails_before_serving() {
    let store = Store::new();
    assert!(Server::builder()
        .service(rpc::notes_service(&store))
        .service(rpc::notes_service(&store))
        .build()
        .is_err());
}
