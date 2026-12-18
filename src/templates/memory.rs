#[tokio::main(flavor = "current_thread")]
async fn main() {
    let server = echo_demo::server();
    let (connection, driver) = flat_rpc::Connection::builder().build().unwrap();
    let (_, result) = tokio::join!(
        echo_demo::call(connection),
        flat_rpc::in_memory::serve(driver, &server)
    );
    result.unwrap();
}
