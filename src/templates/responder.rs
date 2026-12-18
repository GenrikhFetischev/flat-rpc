use flat_rpc::websocket::{accept_server, Request, Response};

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    println!("ws://{}", listener.local_addr().unwrap());
    let (stream, _) = listener.accept().await.unwrap();
    let _ = accept_server(
        stream,
        |_: &Request, response: Response| Ok(response),
        &echo_demo::server(),
        flat_rpc::Extensions::default(),
    ).await;
}
