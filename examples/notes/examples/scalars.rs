#[path = "../generated/scalars/rpc.rs"]
mod rpc;
#[path = "../generated/scalars/schema_generated.rs"]
mod schema;
use flat_rpc_server::{CallContext, Failure, Server};
use schema::scalars::SampleT;
use std::io::{Read, Write};

struct Echo;
impl rpc::Echo for Echo {
    async fn round_trip(&self, _: &CallContext, sample: SampleT) -> Result<SampleT, Failure> {
        let _: &Vec<u8> = &sample.data;
        let _: &Option<Vec<u8>> = &sample.extra;
        Ok(sample)
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() {
    let server = Server::builder()
        .service(rpc::echo_service(&Echo))
        .build()
        .unwrap();
    let mut bytes = Vec::new();
    std::io::stdin().read_to_end(&mut bytes).unwrap();
    let ctx = CallContext::new(
        1,
        "scalars.Echo.RoundTrip",
        Default::default(),
        std::time::Instant::now() + server.limits().timeout,
    );
    let response = server.router().dispatch(ctx, &bytes).await.unwrap();
    std::io::stdout().write_all(&response).unwrap();
}
