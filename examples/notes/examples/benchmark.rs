//! Loopback benchmark only. Both endpoints echo opaque payloads without decoding them.
use flat_rpc_server::{Failure, Limits};
use flat_rpc_websocket::{accept, ErrorResponse, Request, Response};
use futures_util::{SinkExt, StreamExt};
use tokio::net::TcpListener;
use tokio_tungstenite::{accept_hdr_async, tungstenite::Message};

fn local(origin: &str, request: &Request, response: Response) -> Result<Response, ErrorResponse> {
    if request.headers().get("origin").is_some_and(|v| v == origin) {
        Ok(response)
    } else {
        let mut denied = ErrorResponse::new(None);
        *denied.status_mut() = 403.try_into().unwrap();
        Err(denied)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let raw = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let rpc = TcpListener::bind("127.0.0.1:0").await.unwrap();
    println!(
        "{} {}",
        raw.local_addr().unwrap(),
        rpc.local_addr().unwrap()
    );
    let origin = std::env::args().nth(1).unwrap();
    let policy = |req: &Request, resp: Response| local(&origin, req, resp);
    loop {
        tokio::select! {
            socket = raw.accept() => {
                let (stream, _) = socket.unwrap();
                stream.set_nodelay(true).unwrap();
                if let Ok(mut ws) = accept_hdr_async(stream, policy).await {
                    while let Some(Ok(Message::Binary(data))) = ws.next().await {
                        if ws.send(Message::Binary(data)).await.is_err() { break; }
                    }
                }
            }
            socket = rpc.accept() => {
                let (stream, _) = socket.unwrap();
                stream.set_nodelay(true).unwrap();
                let _ = accept(stream, policy, Limits::default(), async |route, data| {
                    match route {
                        "bench.Echo.RoundTrip" => Ok(data.to_vec()),
                        _ => Err(Failure::UnknownMethod),
                    }
                }).await;
            }
        }
    }
}
