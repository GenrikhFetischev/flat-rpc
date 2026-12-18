#[tokio::main(flavor = "current_thread")]
async fn main() {
    let url = std::env::args().nth(1).expect("WebSocket URL");
    let connection = flat_rpc::websocket::Client::new().connect(&url).await.unwrap();
    echo_demo::call(connection).await;
}
