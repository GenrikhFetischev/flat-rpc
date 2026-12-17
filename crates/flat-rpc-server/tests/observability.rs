use flat_rpc_core::{Frame, Kind};
use flat_rpc_server::{serve, Failure, Limits};
use std::sync::Mutex;

#[tokio::test]
async fn lifecycle_is_opt_in_and_metadata_only() {
    static OUTPUT: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    let subscriber = tracing_subscriber::fmt()
        .without_time()
        .with_writer(|| tracing_subscriber::fmt::MakeWriter::make_writer(&OUTPUT))
        .finish();
    let _guard = tracing_subscriber::util::SubscriberInitExt::set_default(subscriber);
    for id in 1..=3 {
        let mut frame = Some(
            Frame {
                id,
                kind: Kind::Request("private.Service.Method"),
                body: b"secret",
            }
            .encode(1024)
            .unwrap(),
        );
        let result = serve(
            Limits::default(),
            async || {
                if frame.is_some() || id == 3 {
                    frame.take()
                } else {
                    std::future::pending().await
                }
            },
            async |_| false,
            async |_, _| {
                if id == 3 {
                    std::future::pending().await
                } else if id == 1 {
                    Ok(b"sensitive".to_vec())
                } else {
                    Err(Failure::Application(1000, "confidential".into()))
                }
            },
        )
        .await;
        if id == 3 {
            assert!(result.is_ok());
        } else {
            assert!(matches!(result, Err(flat_rpc_server::Closed::Writer)));
        }
    }
    drop(_guard);
    let log = String::from_utf8(OUTPUT.lock().unwrap().clone()).unwrap();
    if cfg!(feature = "tracing") {
        assert_eq!(log.matches("request").count(), 3, "{log}");
        assert_eq!(log.matches("response").count(), 1);
        assert_eq!(log.matches("error").count(), 2);
        for value in ["private", "secret", "sensitive", "confidential"] {
            assert!(!log.contains(value));
        }
    } else {
        assert!(log.is_empty());
    }
}
