
struct Handler;

impl Echo for Handler {
    async fn say(&self, _: &flat_rpc::CallContext, message: MessageT) -> Result<MessageT, RpcError> {
        Ok(message)
    }
}

pub fn server() -> flat_rpc::Server<'static> {
    flat_rpc::Server::builder().service(echo_service(&Handler)).build().unwrap()
}
