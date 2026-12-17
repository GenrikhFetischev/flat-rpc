#[path = "../generated/rpc.rs"]
mod rpc;
#[path = "../generated/schema_generated.rs"]
mod schema;

use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
use flat_rpc_server::{serve, Closed, Failure, Limits};
use std::cell::Cell;
#[allow(dead_code, unused_imports)]
#[path = "../generated/errors_generated.rs"]
mod errors;
use rpc::{Notes, RpcError};
use schema::notes::{NoteKeyT, NoteStatusT, NoteT};
use tokio::sync::{mpsc, Notify};

#[derive(Default)]
struct Store {
    calls: Cell<u32>,
    reject: Cell<bool>,
    panic: Cell<bool>,
    started: Notify,
    release: Notify,
}

impl Notes for Store {
    async fn get(&self, key: NoteKeyT) -> Result<NoteT, RpcError> {
        self.calls.set(self.calls.get() + 1);
        self.started.notify_one();
        self.release.notified().await;
        let mut note = NoteT::default();
        note.key = key.key;
        Ok(note)
    }

    async fn exists(&self, _: NoteKeyT) -> Result<NoteStatusT, RpcError> {
        self.calls.set(self.calls.get() + 1);
        assert!(!self.panic.replace(false), "private diagnostic");
        if self.reject.replace(false) {
            return Err(RpcError::Application("access denied".into()));
        }
        let mut status = NoteStatusT::default();
        status.exists = true;
        Ok(status)
    }
}

fn request(id: u32, route: &str) -> Vec<u8> {
    let get = include_bytes!("../../../protocol/fixtures/get.bin");
    Frame {
        id,
        kind: Kind::Request(route),
        body: &get[24..],
    }
    .encode(DEFAULT_LIMIT)
    .unwrap()
}

#[tokio::test(start_paused = true)]
async fn held_get_does_not_block_exists() {
    run(Limits::default(), async |store, tx, mut replies| {
        tx.send(request(1, "notes.Notes.Get")).await.unwrap();
        store.started.notified().await;
        tx.send(request(2, "notes.Notes.Exists")).await.unwrap();
        let reply = replies.recv().await.unwrap();
        let frame = Frame::decode(&reply, DEFAULT_LIMIT).unwrap();
        assert_eq!((frame.id, frame.kind), (2, Kind::Success));
        assert!(flatbuffers::root::<schema::notes::NoteStatus>(frame.body)
            .unwrap()
            .exists());
        store.release.notify_one();
        let last = replies.recv().await.unwrap();
        assert_eq!(Frame::decode(&last, DEFAULT_LIMIT).unwrap().id, 1);
    })
    .await
    .unwrap()
}

async fn run(
    limits: Limits,
    client: impl AsyncFnOnce(&Store, mpsc::Sender<Vec<u8>>, mpsc::Receiver<Vec<u8>>),
) -> Result<(), Closed> {
    let store = Store::default();
    let (tx, mut rx) = mpsc::channel::<Vec<u8>>(2);
    let (out, replies) = mpsc::channel::<Vec<u8>>(2);
    let server = serve(
        limits,
        async || rx.recv().await,
        async move |bytes| out.send(bytes).await.is_ok(),
        async |route, body| {
            rpc::dispatch_notes(&store, route, body)
                .await
                .map_err(|e| match e {
                    RpcError::InvalidRequest => Failure::InvalidRequest,
                    RpcError::UnknownMethod => Failure::UnknownMethod,
                    RpcError::Application(msg) => Failure::Application(1000, msg),
                })
        },
    );
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(60), async {
        tokio::join!(server, client(&store, tx, replies))
    })
    .await
    .unwrap();
    result
}

fn assert_error(bytes: &[u8], id: u32, code: u16) {
    let frame = Frame::decode(bytes, DEFAULT_LIMIT).unwrap();
    assert_eq!((frame.kind, frame.id), (Kind::Error, id));
    let err = errors::root_as_rpc_error(frame.body).unwrap();
    assert_eq!(err.code(), code);
}

const EXISTS: &str = "notes.Notes.Exists";
const GET: &str = "notes.Notes.Get";

#[tokio::test(start_paused = true)]
async fn malformed_unknown_and_application_errors_are_call_local() {
    run(Limits::default(), async |store, tx, mut replies| {
        let mut bad = request(1, EXISTS);
        bad.truncate(33);
        tx.send(bad).await.unwrap();
        assert_error(&replies.recv().await.unwrap(), 1, 2);
        tx.send(request(2, "notes.Notes.Other")).await.unwrap();
        assert_error(&replies.recv().await.unwrap(), 2, 1);
        assert_eq!(store.calls.get(), 0);
        store.reject.set(true);
        tx.send(request(3, EXISTS)).await.unwrap();
        assert_error(&replies.recv().await.unwrap(), 3, 1000);
        tx.send(request(4, EXISTS)).await.unwrap();
        let bytes = replies.recv().await.unwrap();
        assert_eq!(
            Frame::decode(&bytes, DEFAULT_LIMIT).unwrap().kind,
            Kind::Success
        );
    })
    .await
    .unwrap();
}

#[tokio::test(start_paused = true)]
async fn failures_are_sanitized_and_free_slots() {
    run(Limits::default(), async |store, tx, mut replies| {
        store.panic.set(true);
        for (id, route) in [(1, EXISTS), (2, GET)] {
            tx.send(request(id, route)).await.unwrap();
            let bytes = replies.recv().await.unwrap();
            assert_error(&bytes, id, 5);
            let error = errors::root_as_rpc_error(&bytes[8..]).unwrap();
            assert_eq!(error.message(), Some("internal error"));
        }
        tx.send(request(3, EXISTS)).await.unwrap();
        let reply = replies.recv().await.unwrap();
        assert_eq!(
            Frame::decode(&reply, DEFAULT_LIMIT).unwrap().kind,
            Kind::Success
        );
    })
    .await
    .unwrap();
}

#[tokio::test(start_paused = true)]
async fn replay_is_connection_local() {
    for replay in [4, 2] {
        let result = run(Limits::default(), async |store, tx, mut replies| {
            for id in [1, 4] {
                tx.send(request(id, EXISTS)).await.unwrap();
                replies.recv().await.unwrap();
            }
            tx.send(request(replay, EXISTS)).await.unwrap();
            assert!(replies.recv().await.is_none());
            assert_eq!(store.calls.get(), 2);
        })
        .await;
        assert!(matches!(result, Err(Closed::Protocol)));
    }
}

#[tokio::test(start_paused = true)]
async fn overload_consumes_id_and_recovers_after_completion() {
    let limits = Limits {
        max_handlers: 1,
        ..Limits::default()
    };
    for replay in [false, true] {
        let result = run(limits, async |store, tx, mut replies| {
            tx.send(request(1, GET)).await.unwrap();
            store.started.notified().await;
            tx.send(request(2, EXISTS)).await.unwrap();
            assert_error(&replies.recv().await.unwrap(), 2, 4);
            assert_eq!(store.calls.get(), 1);
            store.release.notify_one();
            replies.recv().await.unwrap();
            tx.send(request(if replay { 2 } else { 3 }, EXISTS))
                .await
                .unwrap();
            if replay {
                assert!(replies.recv().await.is_none());
            } else {
                let bytes = replies.recv().await.unwrap();
                assert_eq!(
                    Frame::decode(&bytes, DEFAULT_LIMIT).unwrap().kind,
                    Kind::Success
                );
            }
        })
        .await;
        assert_eq!(replay, matches!(result, Err(Closed::Protocol)));
    }
}

#[tokio::test(start_paused = true)]
async fn stalled_writer_does_not_prevent_disconnect_or_drop_cleanup() {
    let (tx, mut rx) = mpsc::channel(2);
    let stalled = Notify::new();
    let running = Notify::new();
    let (lease, released) = tokio::sync::oneshot::channel::<()>();
    let lease = std::cell::RefCell::new(Some(lease));
    let server = serve(
        Limits::default(),
        async || rx.recv().await,
        async |_| {
            stalled.notify_one();
            std::future::pending().await
        },
        async |route, _| {
            if route == GET {
                let _guard = lease.borrow_mut().take().unwrap();
                running.notify_one();
                return std::future::pending().await;
            }
            Ok(vec![0; 20])
        },
    );
    let client = async {
        tx.send(request(1, EXISTS)).await.unwrap();
        stalled.notified().await;
        tx.send(request(2, GET)).await.unwrap();
        running.notified().await;
        drop(tx);
        assert!(released.await.is_err());
    };
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        tokio::join!(server, client)
    })
    .await
    .unwrap();
    result.unwrap();
}

#[tokio::test(start_paused = true)]
async fn in_flight_write_counts_toward_the_byte_limit() {
    // Each successful frame is exactly 28 bytes. The first is held in the
    // writer, the second is queued and the third cannot even fit an error.
    let limits = Limits {
        max_queued_bytes: 56,
        ..Limits::default()
    };
    let (tx, mut rx) = mpsc::channel(1);
    let writes = Cell::new(0);
    let calls = Cell::new(0);
    let started = Notify::new();
    let server = serve(
        limits,
        async || rx.recv().await,
        async |bytes| {
            assert_eq!(bytes.len(), 28);
            writes.set(writes.get() + 1);
            started.notify_one();
            std::future::pending().await
        },
        async |_, _| {
            calls.set(calls.get() + 1);
            Ok(vec![0; 20])
        },
    );
    let client = async {
        tx.send(request(1, EXISTS)).await.unwrap();
        started.notified().await;
        tx.send(request(2, EXISTS)).await.unwrap();
        tx.send(request(3, EXISTS)).await.unwrap();
    };
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        tokio::join!(server, client)
    })
    .await
    .unwrap();
    assert!(matches!(result, Err(Closed::Backpressure)));
    assert_eq!(writes.get(), 1);
    assert_eq!(calls.get(), 3);
}

#[tokio::test(start_paused = true)]
async fn bad_headers_and_wrong_direction_stop_before_dispatch() {
    for bytes in [
        vec![1, 2],
        include_bytes!("../../../protocol/fixtures/note.bin").to_vec(),
    ] {
        let result = run(Limits::default(), async |store, tx, mut replies| {
            tx.send(bytes).await.unwrap();
            assert!(replies.recv().await.is_none());
            assert_eq!(store.calls.get(), 0);
        })
        .await;
        assert!(matches!(result, Err(Closed::Protocol)));
    }
}

#[tokio::test(start_paused = true)]
async fn oversized_completion_returns_internal_if_it_fits() {
    let limits = Limits {
        max_queued_bytes: 128,
        ..Limits::default()
    };
    let (tx, mut rx) = mpsc::channel(1);
    let (out, mut replies) = mpsc::channel::<Vec<u8>>(1);
    let server = serve(
        limits,
        async || rx.recv().await,
        async move |bytes| out.send(bytes).await.is_ok(),
        async |_, _| Ok(vec![0; 128]),
    );
    let client = async {
        tx.send(request(1, EXISTS)).await.unwrap();
        assert_error(&replies.recv().await.unwrap(), 1, 5);
        drop(tx);
    };
    let (result, ()) = tokio::time::timeout(std::time::Duration::from_secs(2), async {
        tokio::join!(server, client)
    })
    .await
    .unwrap();
    result.unwrap();
}

#[tokio::test(start_paused = true)]
async fn failed_write_ends_connection_without_retry() {
    let (tx, mut rx) = mpsc::channel(1);
    tx.send(request(1, EXISTS)).await.unwrap();
    let writes = Cell::new(0);
    let server = serve(
        Limits::default(),
        async || rx.recv().await,
        async |_| {
            writes.set(writes.get() + 1);
            false
        },
        async |_, _| Err(Failure::UnknownMethod),
    );
    let result = tokio::time::timeout(std::time::Duration::from_secs(2), server)
        .await
        .unwrap();
    assert!(matches!(result, Err(Closed::Writer)));
    assert_eq!(writes.get(), 1);
}
