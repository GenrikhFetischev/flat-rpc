#![cfg(all(feature = "client", feature = "websocket"))]
use flat_rpc::{
    websocket::Client,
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
    let handle = Client::new().connect(&url).await.unwrap();
    let other = handle.clone();
    assert_eq!(handle.call("S.a", &[1]).await, Ok(vec![2]));
    assert_eq!(other.call("S.a", &[1]).await, Ok(vec![2]));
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
    let task = tokio::spawn(driver);
    let data = vec![1; 900_000];
    for _ in 0..24 {
        let handle = handle.clone();
        let body = data.clone();
        tokio::spawn(async move {
            let _ = handle.call("S.a", &body).await;
        });
        tokio::task::yield_now().await;
    }
    handle.close().await;
    tokio::time::timeout(std::time::Duration::from_secs(3), task)
        .await
        .unwrap()
        .unwrap();
    drop(peer);
}
