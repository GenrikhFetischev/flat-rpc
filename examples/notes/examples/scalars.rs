#[path = "../generated/scalars/rpc.rs"]
mod rpc;
#[path = "../generated/scalars/schema_generated.rs"]
mod schema;
use flat_rpc_server::{CallContext, Failure, Server};
use schema::scalars::{DrawingT, SampleT};
use std::io::{Read, Write};

struct Echo;
impl rpc::Echo for Echo {
    async fn draw(&self, _: &CallContext, drawing: DrawingT) -> Result<DrawingT, Failure> {
        Ok(drawing)
    }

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
        std::env::args().nth(1).unwrap(),
        Default::default(),
        std::time::Instant::now() + server.limits().timeout,
    );
    let response = match server.router().dispatch(ctx, &bytes).await {
        Ok(response) => response,
        Err(Failure::InvalidRequest) => std::process::exit(2),
        Err(error) => panic!("unexpected failure: {error:?}"),
    };
    std::io::stdout().write_all(&response).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Count(Cell<usize>);
    impl rpc::Echo for Count {
        async fn draw(&self, _: &CallContext, _: DrawingT) -> Result<DrawingT, Failure> {
            unreachable!()
        }

        async fn round_trip(&self, _: &CallContext, sample: SampleT) -> Result<SampleT, Failure> {
            self.0.set(self.0.get() + 1);
            Ok(sample)
        }
    }

    #[tokio::test]
    async fn seeded_mutations_do_not_panic_or_dispatch_rejected_requests() {
        let handler = Count(Cell::new(0));
        let server = Server::builder()
            .service(rpc::echo_service(&handler))
            .build()
            .unwrap();
        let mut sample = SampleT::default();
        sample.label = "α".into();
        sample.data = vec![0, 1, 255];
        sample.signed = i64::MIN;
        let mut builder = flatbuffers::FlatBufferBuilder::new();
        let offset = sample.pack(&mut builder);
        builder.finish(offset, None);
        let source = builder.finished_data();
        let mut seed = 0xc0ffeeu32;
        let mut accepted = 0;
        for i in 0..source.len() + 2048 {
            let mut data = source.to_vec();
            if i < source.len() {
                data.truncate(i);
            } else {
                seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                data[seed as usize % source.len()] ^= 1 << (seed >> 29);
            }
            let ctx = CallContext::new(
                i as u32 + 1,
                "scalars.Echo.RoundTrip",
                Default::default(),
                std::time::Instant::now() + server.limits().timeout,
            );
            match server.router().dispatch(ctx, &data).await {
                Err(Failure::InvalidRequest) => (),
                Ok(reply) => {
                    let decoded = flatbuffers::root::<schema::scalars::Sample>(&reply)
                        .unwrap()
                        .unpack();
                    assert_eq!(
                        decoded,
                        flatbuffers::root::<schema::scalars::Sample>(&data)
                            .unwrap()
                            .unpack()
                    );
                    accepted += 1;
                }
                other => panic!("seed {seed}: {other:?}"),
            }
            assert_eq!(handler.0.get(), accepted);
        }
        assert!(accepted > 0 && accepted < 2048);
    }
}
