#![cfg(all(feature = "client", feature = "websocket"))]
use flat_rpc::{
    websocket::{Client, Lifecycle, Loss},
    wire::{Frame, Kind, DEFAULT_LIMIT},
};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_async, tungstenite::Message};

#[tokio::test]
async fn managed_calls_and_close_share_one_socket() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let peer = tokio::spawn(async move {
        let mut socket = accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        for id in 1..=2 {
            let Message::Binary(data) = socket.next().await.unwrap().unwrap() else {
                panic!()
            };
            assert_eq!(
                Frame::decode(&data, DEFAULT_LIMIT).unwrap(),
                Frame {
                    id,
                    kind: Kind::Request("S.a"),
                    body: &[1]
                }
            );
            socket
                .send(Message::Binary(
                    Frame {
                        id,
                        kind: Kind::Success,
                        body: &[2],
                    }
                    .encode(DEFAULT_LIMIT)
                    .unwrap()
                    .into(),
                ))
                .await
                .unwrap();
        }
        assert!(matches!(socket.next().await, Some(Ok(Message::Close(_)))));
    });
    let handle = Client::new()
        .caller(flat_rpc::Connection::builder().max_frame_size(128))
        .connect(&url)
        .await
        .unwrap();
    let other = handle.clone();
    assert_eq!(
        other.call("S.a", &[0; 129]).await,
        Err(flat_rpc::ClientError::InvalidRequest)
    );
    assert_eq!(handle.call("S.a", &[1]).await, Ok(vec![2]));
    assert_eq!(other.call("S.a", &[1]).await, Ok(vec![2]));
    // On the single-thread runtime the driver cannot run during this poll.
    use futures_util::FutureExt;
    assert!(other.close().now_or_never().is_none());
    other.close().await;
    assert!(!handle.is_connected());
    tokio::time::timeout(std::time::Duration::from_secs(3), peer)
        .await
        .unwrap()
        .unwrap();
}
#[tokio::test]
async fn host_drives_connection_until_close() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let peer = async {
        let mut socket = accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        assert!(matches!(socket.next().await, Some(Ok(Message::Close(_)))));
    };
    let caller = async {
        let (handle, driver) = Client::new().connect_with_driver(&url).await.unwrap();
        handle.close().await;
        driver.await;
    };
    tokio::time::timeout(std::time::Duration::from_secs(3), async {
        tokio::join!(peer, caller);
    })
    .await
    .unwrap();
}
#[test]
fn rejects_protocol_headers_and_header_injection() {
    for name in [
        "Host",
        "Connection",
        "uPgRaDe",
        "Sec-WebSocket-Key",
        "sec-websocket-protocol",
        "Sec-WebSocket-Extensions",
        "Content-Length",
        "Transfer-Encoding",
        "invalid name",
    ] {
        assert!(Client::new().header(name, "secret").is_err(), "{name}");
    }
    assert!(Client::new()
        .header("Authorization", "token\r\nHost: evil")
        .is_err());
}
#[tokio::test]
async fn tls_requires_both_trusted_root_and_matching_host() {
    use tokio_rustls::{
        rustls::{pki_types::PrivatePkcs8KeyDer, ServerConfig},
        TlsAcceptor,
    };
    use tokio_tungstenite::{accept_hdr_async, tungstenite::handshake::server::Request};
    for (name, trust, valid) in [
        ("127.0.0.1", false, false),
        ("wrong.example", true, false),
        ("127.0.0.1", true, true),
    ] {
        let identity = rcgen::generate_simple_self_signed(vec![name.to_owned()]).unwrap();
        let key = PrivatePkcs8KeyDer::from(identity.key_pair.serialize_der());
        let cert = identity.cert.der().clone();
        let tls = TlsAcceptor::from(std::sync::Arc::new(
            ServerConfig::builder_with_provider(
                tokio_rustls::rustls::crypto::aws_lc_rs::default_provider().into(),
            )
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(vec![cert.clone()], key.into())
            .unwrap(),
        ));
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("wss://{}", listener.local_addr().unwrap());
        let server = async {
            let stream = tls.accept(listener.accept().await.unwrap().0).await;
            if valid {
                let mut socket =
                    accept_hdr_async(stream.unwrap(), |request: &Request, response| {
                        assert_eq!(request.headers()["authorization"], "Bearer private");
                        Ok(response)
                    })
                    .await
                    .unwrap();
                assert!(matches!(socket.next().await, Some(Ok(Message::Close(_)))));
            } else {
                assert!(stream.is_err());
            }
        };
        let caller = async {
            let mut client = Client::new()
                .header("Authorization", "Bearer private")
                .unwrap();
            if trust {
                client = client.add_root(cert.as_ref()).unwrap();
            }
            let result = client.connect(&url).await;
            if valid {
                result.unwrap().close().await;
            } else {
                assert!(result.is_err());
            }
        };
        tokio::time::timeout(std::time::Duration::from_secs(5), async {
            tokio::join!(server, caller);
        })
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn close_interrupts_backpressure_from_a_peer_that_stops_reading() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (connection, peer) = tokio::join!(Client::new().connect_with_driver(&url), async {
        accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap()
    });
    let (handle, driver) = connection.unwrap();
    use futures_util::FutureExt;
    use std::future::IntoFuture;
    let mut driver = std::pin::pin!(driver);
    let data = vec![1; 900_000];
    let mut pending = Vec::new();
    for _ in 0..64 {
        let mut call = handle.call("S.a", &data).into_future();
        assert!(call.as_mut().now_or_never().is_none());
        pending.push(call);
        assert!(driver.as_mut().now_or_never().is_none());
        if handle.stats().buffered_bytes > 0 {
            break;
        }
    }
    // A write remains charged after polling the driver against the unread socket.
    assert!(handle.stats().buffered_bytes > 0);
    handle.close().await;
    tokio::time::timeout(std::time::Duration::from_secs(3), driver)
        .await
        .unwrap();
    drop(peer);
}

#[tokio::test]
async fn handshake_keeps_credentials_out_of_trace_logs() {
    struct Capture(std::sync::Mutex<String>);
    impl log::Log for Capture {
        fn enabled(&self, _: &log::Metadata) -> bool {
            true
        }
        fn log(&self, record: &log::Record) {
            use std::fmt::Write;
            writeln!(self.0.lock().unwrap(), "{}", record.args()).unwrap();
        }
        fn flush(&self) {}
    }
    static TRACE: Capture = Capture(std::sync::Mutex::new(String::new()));
    log::set_logger(&TRACE).unwrap();
    log::set_max_level(log::LevelFilter::Trace);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!(
        "ws://{}/?token=query-secret",
        listener.local_addr().unwrap()
    );
    let client = Client::new()
        .header("Authorization", "Bearer auth-secret")
        .unwrap()
        .header("Cookie", "id=cookie-secret")
        .unwrap();
    let (connection, _peer) = tokio::join!(client.connect(&url), async {
        accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap()
    });
    connection.unwrap().close().await;
    log::trace!("capture enabled");
    let output = TRACE.0.lock().unwrap().clone();
    assert!(output.contains("capture enabled"));
    for secret in ["query-secret", "auth-secret", "cookie-secret"] {
        assert!(!output.contains(secret));
    }
}

#[tokio::test]
async fn rejects_invalid_or_unrequested_upgrade_options() {
    use tokio_tungstenite::{
        accept_hdr_async,
        tungstenite::handshake::server::{Request, Response},
    };
    for (name, value) in [
        ("sec-websocket-accept", "invalid"),
        ("upgrade", "h2c"),
        ("connection", "keep-alive"),
        ("sec-websocket-protocol", "unrequested"),
        ("sec-websocket-extensions", "permessage-deflate"),
    ] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let server = async {
            accept_hdr_async(
                listener.accept().await.unwrap().0,
                |_: &Request, mut response: Response| {
                    response.headers_mut().insert(name, value.parse().unwrap());
                    Ok(response)
                },
            )
            .await
            .unwrap()
        };
        let (connection, _peer) = tokio::join!(Client::new().connect(&url), server);
        assert!(connection.is_err(), "{name}");
    }
}

#[tokio::test]
async fn observes_sanitized_default_close() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (client, mut rx) = observed_client();
    let peer = tokio::spawn(async move {
        let mut ws = accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap();
        ws.close(Some(tokio_tungstenite::tungstenite::protocol::CloseFrame {
            code: 1000.into(),
            reason: "secret".into(),
        }))
        .await
        .unwrap();
    });
    let c = client.connect(&url).await.unwrap();
    peer.await.unwrap();
    for event in [
        Lifecycle::Connecting(0),
        Lifecycle::Open,
        Lifecycle::Closing,
        Lifecycle::Closed(Loss::Peer),
    ] {
        assert_eq!(rx.recv().await, Some(event));
    }
    assert!(!c.is_connected());
}

#[tokio::test]
async fn committed_call_is_never_replayed() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let peer = tokio::spawn(async move {
        let mut commits = vec![];
        for expected in [1, 2] {
            let mut ws = accept_async(listener.accept().await.unwrap().0)
                .await
                .unwrap();
            let bytes = ws.next().await.unwrap().unwrap().into_data();
            let request = Frame::decode(&bytes, DEFAULT_LIMIT).unwrap();
            assert_eq!(request.id, 1);
            commits.push(request.body[0]);
            if expected == 2 {
                ws.send(Message::Binary(
                    Frame {
                        id: 1,
                        kind: Kind::Success,
                        body: &commits,
                    }
                    .encode(DEFAULT_LIMIT)
                    .unwrap()
                    .into(),
                ))
                .await
                .unwrap();
                assert!(matches!(ws.next().await, Some(Ok(Message::Close(_)))));
            }
        }
    });
    let (client, mut rx) = observed_client();
    let c = client.reconnect(1).connect(&url).await.unwrap();
    let fresh = c.typed_call("S.a", vec![2], Ok);
    assert_eq!(
        c.call("S.a", &[1]).await,
        Err(flat_rpc::ClientError::Disconnected {
            outcome_unknown: true
        })
    );
    while !matches!(
        rx.recv().await.unwrap(),
        Lifecycle::Backoff { attempt: 1, .. }
    ) {}
    assert_eq!(
        c.call("S.a", &[3]).await,
        Err(flat_rpc::ClientError::Disconnected {
            outcome_unknown: false
        })
    );
    assert_eq!(rx.recv().await, Some(Lifecycle::Connecting(1)));
    assert_eq!(rx.recv().await, Some(Lifecycle::Open));
    assert_eq!(fresh.await, Ok(vec![1, 2]));
    c.close().await;
    peer.await.unwrap();
}

#[tokio::test]
async fn credentials_refreshed_until_retry_limit_or_close() {
    use tokio_tungstenite::{
        accept_hdr_async,
        tungstenite::handshake::server::{Request, Response},
    };
    for stop in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let peer = tokio::spawn(async move {
            for i in 0..=if stop { 0 } else { 2 } {
                let result = accept_hdr_async(
                    listener.accept().await.unwrap().0,
                    |req: &Request, res: Response| {
                        assert_eq!(req.headers()["authorization"], format!("Bearer {i}"));
                        if i == 0 {
                            Ok(res)
                        } else {
                            Err(tokio_tungstenite::tungstenite::http::Response::builder()
                                .status(401)
                                .body(None)
                                .unwrap())
                        }
                    },
                )
                .await;
                assert_eq!(result.is_ok(), i == 0);
            }
        });
        let (client, mut rx) = observed_client();
        let mut count = 0;
        let c = client
            .reconnect(2)
            .authorization(move || {
                let value = format!("Bearer {count}");
                count += 1;
                Ok(value)
            })
            .connect(&url)
            .await
            .unwrap();
        assert_eq!(rx.recv().await, Some(Lifecycle::Connecting(0)));
        assert_eq!(rx.recv().await, Some(Lifecycle::Open));
        for n in 1..=2 {
            let Lifecycle::Backoff { attempt, delay, .. } = rx.recv().await.unwrap() else {
                panic!()
            };
            assert_eq!(attempt, n);
            assert!((125 * n as u128..=250 * n as u128).contains(&delay.as_millis()));
            if stop {
                c.close().await;
                break;
            }
            assert_eq!(rx.recv().await, Some(Lifecycle::Connecting(n)));
        }
        assert_eq!(rx.recv().await, Some(Lifecycle::Closing));
        assert_eq!(
            rx.recv().await,
            Some(Lifecycle::Closed(if stop {
                Loss::Local
            } else {
                Loss::Handshake
            }))
        );
        peer.await.unwrap();
    }
}

#[tokio::test]
async fn native_heartbeat_requires_pong() {
    use std::time::Duration;
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("ws://{}", listener.local_addr().unwrap());
    let (client, mut rx) = observed_client();
    let client = client.heartbeat(Duration::from_millis(100)).unwrap();
    let (c, ws) = tokio::join!(client.connect(&url), async {
        accept_async(listener.accept().await.unwrap().0)
            .await
            .unwrap()
    });
    let c = c.unwrap();
    let mut ws = ws;
    assert!(matches!(ws.next().await, Some(Ok(Message::Ping(_)))));
    ws.flush().await.unwrap();
    assert!(matches!(ws.next().await, Some(Ok(Message::Ping(_)))));
    tokio::time::timeout(Duration::from_secs(3), async {
        while !matches!(rx.recv().await.unwrap(), Lifecycle::Closed(Loss::Heartbeat)) {}
    })
    .await
    .unwrap();
    assert!(!c.is_connected());
}

#[tokio::test]
async fn protocol_violations_are_terminal_even_with_recovery() {
    use tokio::io::AsyncWriteExt;
    for invalid in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (client, mut rx) = observed_client();
        let client = client.reconnect(3);
        let (c, mut ws) = tokio::join!(client.connect(&url), async {
            accept_async(listener.accept().await.unwrap().0)
                .await
                .unwrap()
        });
        let c = c.unwrap();
        if invalid {
            // Invalid WebSocket opcode.
            ws.get_mut().write_all(&[0x83, 0]).await.unwrap();
        } else {
            ws.send(Message::Binary(vec![0].into())).await.unwrap();
        }
        for event in [
            Lifecycle::Connecting(0),
            Lifecycle::Open,
            Lifecycle::Closing,
            Lifecycle::Closed(Loss::Protocol),
        ] {
            assert_eq!(rx.recv().await, Some(event));
        }
        assert!(!c.is_connected());
    }
}

fn observed_client() -> (Client, tokio::sync::mpsc::UnboundedReceiver<Lifecycle>) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    (
        Client::new().observe(move |event| tx.send(event).unwrap()),
        rx,
    )
}

#[tokio::test]
async fn dropping_custom_driver_observes_one_shutdown() {
    for poll in [false, true] {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("ws://{}", listener.local_addr().unwrap());
        let (client, mut rx) = observed_client();
        let (connected, peer) =
            tokio::join!(client.reconnect(1).connect_with_driver(&url), async {
                accept_async(listener.accept().await.unwrap().0)
                    .await
                    .unwrap()
            });
        let (c, driver) = connected.unwrap();
        let mut driver = Box::pin(driver);
        assert_eq!(rx.recv().await, Some(Lifecycle::Connecting(0)));
        assert_eq!(rx.recv().await, Some(Lifecycle::Open));
        if poll {
            drop(peer);
            tokio::select! {
                ()=&mut driver=>panic!("expected backoff"),
                event=rx.recv()=>assert!(matches!(event,Some(Lifecycle::Backoff{..}))),
            }
        }
        drop(driver);
        assert!(!c.is_connected());
        assert_eq!(rx.recv().await, Some(Lifecycle::Closing));
        assert_eq!(rx.recv().await, Some(Lifecycle::Closed(Loss::Local)));
        assert_eq!(rx.recv().await, None);
    }
}
