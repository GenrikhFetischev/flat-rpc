//! Drop a loopback socket and observe a fresh authenticated handshake.
use flat_rpc_websocket::{Client, Lifecycle};
use futures_util::StreamExt;
use std::time::Duration;
use tokio::net::TcpListener;
use tokio_tungstenite::{
    accept_hdr_async,
    tungstenite::{
        handshake::server::{Request, Response},
        Message,
    },
};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("ws://{}", listener.local_addr()?);
    let peer = tokio::spawn(async move {
        for attempt in 1..=2 {
            let (stream, _) = listener.accept().await.unwrap();
            let mut socket = accept_hdr_async(stream, |req: &Request, res: Response| {
                assert_eq!(
                    req.headers()["authorization"],
                    format!("Bearer demo-{attempt}")
                );
                Ok(res)
            })
            .await
            .unwrap();
            if attempt == 2 {
                assert!(matches!(socket.next().await, Some(Ok(Message::Close(_)))));
            }
            // Drop the first socket without a close handshake.
        }
    });
    let (opened, mut events) = tokio::sync::mpsc::channel(2);
    let mut attempt = 0;
    let connection = Client::new()
        .authorization(move || {
            // Use wss and a nonblocking credential lookup for real credentials.
            attempt += 1;
            Ok(format!("Bearer demo-{attempt}"))
        })
        .observe(move |event| {
            println!("{event:?}");
            if event == Lifecycle::Open {
                let _ = opened.try_send(());
            }
        })
        .heartbeat(Duration::from_secs(30))?
        .reconnect(3)
        .connect(&url)
        .await?;
    for _ in 0..2 {
        events
            .recv()
            .await
            .ok_or("connection closed before recovery")?;
    }
    connection.close().await;
    peer.await?;
    Ok(())
}
