
pub async fn call(connection: flat_rpc::Connection) {
    let mut message = MessageT::default();
    message.text = Some("hello".into());
    let reply = EchoClient::new(connection.clone()).say(message).await.unwrap();
    assert_eq!(reply.text.as_deref(), Some("hello"));
    println!("{}", reply.text.unwrap());
    connection.close().await;
}
