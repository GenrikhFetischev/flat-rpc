use flat_rpc_client::*;
use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
use futures_util::FutureExt;
use std::future::IntoFuture;
#[tokio::test]
async fn lazy_calls_share_one_id_space_and_correlate_reverse_replies() {
    let (c, mut driver) = Connection::builder().build().unwrap();
    let other = c.clone();
    let mut a = c.call("S.a", &[1]).into_future();
    assert_eq!(c.pending_count(), 0);
    assert!(driver.next().now_or_never().is_none());
    let mut b = other.call("S.a", &[2]).into_future();
    assert!(a.as_mut().now_or_never().is_none());
    assert!(b.as_mut().now_or_never().is_none());
    for id in 1..=2 {
        let w = driver.next().await.unwrap();
        assert_eq!(
            Frame::decode(w.bytes(), DEFAULT_LIMIT).unwrap(),
            Frame {
                id,
                kind: Kind::Request("S.a"),
                body: &[id as u8]
            }
        );
        w.sent();
    }
    for id in [2, 1] {
        driver
            .receive(
                &Frame {
                    id,
                    kind: Kind::Success,
                    body: &[id as u8 + 10],
                }
                .encode(DEFAULT_LIMIT)
                .unwrap(),
            )
            .unwrap();
    }
    assert_eq!(a.await, Ok(vec![11]));
    assert_eq!(b.await, Ok(vec![12]));
    assert_eq!(c.pending_count(), 0);
}
#[tokio::test]
async fn drop_reclaims_queue_but_in_flight_bytes_remain_charged() {
    let (c, mut d) = Connection::builder()
        .max_pending(1)
        .max_buffered_bytes(16)
        .build()
        .unwrap();
    let mut a = c.call("S.a", &[]).into_future();
    assert!(a.as_mut().now_or_never().is_none());
    assert_eq!(c.call("S.a", &[]).await, Err(ClientError::Capacity));
    drop(a);
    assert_eq!(c.stats().buffered_bytes, 0);
    assert!(d.next().now_or_never().is_none());
    let mut b = c.call("S.b", &[]).into_future();
    assert!(b.as_mut().now_or_never().is_none());
    let w = d.next().await.unwrap();
    assert_eq!(Frame::decode(w.bytes(), DEFAULT_LIMIT).unwrap().id, 2);
    drop(b);
    assert_eq!(c.call("S.a", &[]).await, Err(ClientError::Capacity));
    w.sent();
    d.receive(&[1, 2, 0, 0, 2, 0, 0, 0]).unwrap();
    assert_eq!(c.stats().buffered_bytes, 0);
    assert_eq!(c.stats().rejected, 2);
    assert_eq!(c.stats().failed, 2);
}
#[tokio::test]
async fn exhaustion_drains_then_closes() {
    let (c, mut d) = Connection::builder().id_limit(1).build().unwrap();
    let mut a = c.call("S.a", &[]).into_future();
    assert!(a.as_mut().now_or_never().is_none());
    assert_eq!(c.call("S.a", &[]).await, Err(ClientError::IdExhausted));
    d.next().await.unwrap().sent();
    d.receive(&flat_rpc_core::encode_error(1, 123, "bad", DEFAULT_LIMIT).unwrap())
        .unwrap();
    assert!(
        matches!(a.await,Err(ClientError::Remote{code:123,message:Some(m),details:None,retry_after_ms:0}) if m=="bad")
    );
    assert!(d.next().await.is_none());
    assert_eq!(c.state(), ConnectionState::Closed);
}
#[tokio::test]
async fn failed_write_distinguishes_queued_calls() {
    let (c, mut d) = Connection::builder().build().unwrap();
    let mut a = c.call("S.a", &[]).into_future();
    let mut b = c.call("S.b", &[]).into_future();
    assert!(a.as_mut().now_or_never().is_none());
    assert!(b.as_mut().now_or_never().is_none());
    drop(d.next().await.unwrap());
    assert_eq!(
        a.await,
        Err(ClientError::Disconnected {
            outcome_unknown: true
        })
    );
    assert_eq!(
        b.await,
        Err(ClientError::Disconnected {
            outcome_unknown: false
        })
    );
    assert_eq!(c.stats().buffered_bytes, 0);
    assert!(!c.is_connected());
}
#[tokio::test(start_paused = true)]
async fn timeout_releases_unsent_request() {
    use std::time::Duration;
    let (c, mut d) = Connection::builder()
        .timer(tokio::time::sleep)
        .build()
        .unwrap();
    let mut a = c
        .call("S.a", &[])
        .timeout(Duration::from_millis(5))
        .into_future();
    assert!(a.as_mut().now_or_never().is_none());
    tokio::time::advance(Duration::from_millis(5)).await;
    assert_eq!(a.await, Err(ClientError::Timeout));
    assert_eq!(c.stats().timed_out, 1);
    assert!(d.next().now_or_never().is_none());
}
#[cfg(feature = "tokio-util")]
#[tokio::test]
async fn token_cancels_intercepted_calls() {
    let token = tokio_util::sync::CancellationToken::new();
    let (c, mut d) = Connection::builder()
        .interceptor(|route, _, next| {
            Box::pin(async move {
                assert_eq!(route, "S.a");
                next.await
            })
        })
        .build()
        .unwrap();
    let mut a = c
        .call("S.a", &[])
        .cancellation_token(token.clone())
        .into_future();
    assert!(a.as_mut().now_or_never().is_none());
    token.cancel();
    assert_eq!(a.await, Err(ClientError::Aborted));
    assert_eq!(c.pending_count(), 0);
    assert!(d.next().now_or_never().is_none());
}
#[tokio::test]
async fn delayed_middleware_allows_other_calls_and_sees_replies() {
    let (c, mut d) = Connection::builder()
        .interceptor(|route, body, next| {
            Box::pin(async move {
                if route == "S.slow" {
                    std::future::pending::<()>().await
                }
                assert_eq!(body, &[5]);
                let mut reply = next.await?;
                reply.push(7);
                Ok(reply)
            })
        })
        .build()
        .unwrap();
    let mut slow = c.call("S.slow", &[]).into_future();
    assert!(slow.as_mut().now_or_never().is_none());
    let mut fast = c.call("S.fast", &[5]).into_future();
    assert!(fast.as_mut().now_or_never().is_none());
    d.next().now_or_never().unwrap().unwrap().sent();
    d.receive(&[1, 2, 0, 0, 1, 0, 0, 0, 6]).unwrap();
    assert_eq!(fast.await, Ok(vec![6, 7]));
    c.close().await;
    assert_eq!(
        slow.await,
        Err(ClientError::Disconnected {
            outcome_unknown: false
        })
    );
}
#[tokio::test]
async fn never_issued_id_closes_connection() {
    let (c, mut d) = Connection::builder().build().unwrap();
    let mut call = c.call("S.a", &[]).into_future();
    assert!(call.as_mut().now_or_never().is_none());
    d.next().await.unwrap().sent();
    assert_eq!(
        d.receive(&[1, 2, 0, 0, 2, 0, 0, 0]),
        Err(ClientError::Protocol)
    );
    assert_eq!(call.await, Err(ClientError::Protocol));
    assert_eq!(c.pending_count(), 0);
    assert!(d.next().await.is_none());
}
#[tokio::test]
async fn close_releases_admission_during_middleware() {
    let (c, _d) = Connection::builder()
        .interceptor(|_, _, _| Box::pin(std::future::pending()))
        .build()
        .unwrap();
    let mut call = c.call("S.a", &[]).into_future();
    assert!(call.as_mut().now_or_never().is_none());
    assert_eq!(c.pending_count(), 1);
    c.close().await;
    assert_eq!(c.pending_count(), 0);
}
#[test]
fn remote_codes_preserve_unknown_framework_values() {
    assert_eq!(RemoteCode::from(123), RemoteCode::RemoteUnknown(123));
    assert_eq!(RemoteCode::from(1000), RemoteCode::Application(1000));
}
#[tokio::test]
async fn shutdown_during_middleware_cannot_claim_unsent_after_write() {
    let (c, mut d) = Connection::builder()
        .interceptor(|_, _, next| {
            Box::pin(async move {
                let _ = next.await;
                std::future::pending().await
            })
        })
        .build()
        .unwrap();
    let mut call = c.call("S.a", &[]).into_future();
    assert!(call.as_mut().now_or_never().is_none());
    d.next().await.unwrap().sent();
    drop(d);
    assert_eq!(
        call.await,
        Err(ClientError::Disconnected {
            outcome_unknown: true
        })
    );
}
#[tokio::test]
async fn cached_reply_counts_as_completed_without_sending() {
    let (c, mut d) = Connection::builder()
        .interceptor(|_, _, _| Box::pin(async { Ok(vec![3]) }))
        .build()
        .unwrap();
    assert_eq!(c.call("S.a", &[]).await, Ok(vec![3]));
    assert_eq!(c.stats().completed, 1);
    assert_eq!(c.stats().failed, 0);
    assert_eq!(c.pending_count(), 0);
    assert!(d.next().now_or_never().is_none());
}
#[cfg(feature = "tokio-util")]
#[tokio::test]
async fn driver_skips_cancelled_request_before_caller_repoll() {
    let token = tokio_util::sync::CancellationToken::new();
    let (c, mut d) = Connection::builder().build().unwrap();
    let mut call = c
        .call("S.a", &[])
        .cancellation_token(token.clone())
        .into_future();
    assert!(call.as_mut().now_or_never().is_none());
    token.cancel();
    assert!(d.next().now_or_never().is_none());
    assert_eq!(c.pending_count(), 0);
    assert_eq!(c.stats().buffered_bytes, 0);
    assert_eq!(call.await, Err(ClientError::Aborted));
}
#[tokio::test(start_paused = true)]
async fn timer_at_handoff_and_reply_does_not_override_settled_calls() {
    use std::time::Duration;
    let (c, mut d) = Connection::builder()
        .timer(tokio::time::sleep)
        .build()
        .unwrap();
    let mut a = c.call("S.a", &[]).into_future();
    let mut b = c.call("S.b", &[]).into_future();
    let mut queued = c.call("S.c", &[]).into_future();
    for call in [&mut a, &mut b, &mut queued] {
        assert!(call.as_mut().now_or_never().is_none())
    }
    d.next().await.unwrap().sent();
    d.next().await.unwrap().sent();
    d.receive(&[1, 2, 0, 0, 1, 0, 0, 0]).unwrap();
    tokio::time::advance(Duration::from_secs(11)).await;
    assert!(d.next().now_or_never().is_none());
    d.receive(&[1, 2, 0, 0, 2, 0, 0, 0]).unwrap();
    assert_eq!(a.await, Ok(vec![]));
    assert_eq!(b.await, Err(ClientError::Timeout));
    assert_eq!(queued.await, Err(ClientError::Timeout));
    assert_eq!(c.stats().timed_out, 2);
}
#[tokio::test(start_paused = true)]
async fn suspended_cache_misses_cannot_win_after_close_or_timeout() {
    for close in [true, false] {
        let (c, _d) = Connection::builder()
            .timer(tokio::time::sleep)
            .interceptor(|_, _, _| {
                Box::pin(async {
                    tokio::task::yield_now().await;
                    Ok(vec![1])
                })
            })
            .build()
            .unwrap();
        let mut call = c.call("S.a", &[]).into_future();
        assert!(call.as_mut().now_or_never().is_none());
        if close {
            c.close().await
        } else {
            tokio::time::advance(std::time::Duration::from_secs(11)).await
        }
        assert_eq!(
            call.await,
            Err(if close {
                ClientError::Disconnected {
                    outcome_unknown: false,
                }
            } else {
                ClientError::Timeout
            })
        );
        assert_eq!(c.stats().failed, 1);
    }
}
#[cfg(feature = "tokio-util")]
#[tokio::test]
async fn cancellation_before_reply_wins_but_settled_reply_survives_close() {
    let token = tokio_util::sync::CancellationToken::new();
    let (c, mut d) = Connection::builder().build().unwrap();
    let mut a = c
        .call("S.a", &[])
        .cancellation_token(token.clone())
        .into_future();
    let mut b = c
        .call("S.b", &[])
        .cancellation_token(token.clone())
        .into_future();
    for call in [&mut a, &mut b] {
        assert!(call.as_mut().now_or_never().is_none())
    }
    d.next().await.unwrap().sent();
    d.next().await.unwrap().sent();
    d.receive(&[1, 2, 0, 0, 1, 0, 0, 0]).unwrap();
    token.cancel();
    d.receive(&[1, 2, 0, 0, 2, 0, 0, 0]).unwrap();
    c.close().await;
    assert_eq!(a.await, Ok(vec![]));
    assert_eq!(b.await, Err(ClientError::Aborted));
    assert_eq!(c.stats().failed, 1);
    assert_eq!(c.stats().completed, 1);
}

#[cfg(feature = "tokio-util")]
#[tokio::test]
async fn one_token_retires_group_and_leaves_other_typed_calls_live() {
    let (connection, mut driver) = Connection::builder().build().unwrap();
    let token = tokio_util::sync::CancellationToken::new();
    let grouped = || {
        connection
            .typed_call("S.a", vec![], Ok)
            .cancellation_token(token.clone())
            .into_future()
    };
    let (mut a, mut b) = (grouped(), grouped());
    let mut other = connection.typed_call("S.a", vec![], Ok).into_future();
    for call in [&mut a, &mut b, &mut other] {
        assert!(call.as_mut().now_or_never().is_none());
        driver.next().await.unwrap().sent();
    }
    token.cancel();
    assert_eq!(a.await, Err(ClientError::Aborted));
    assert_eq!(b.await, Err(ClientError::Aborted));
    assert_eq!(connection.pending_count(), 1);
    for id in 1..=3 {
        driver
            .receive(
                &Frame {
                    id,
                    kind: Kind::Success,
                    body: &[id as u8],
                }
                .encode(DEFAULT_LIMIT)
                .unwrap(),
            )
            .unwrap();
    }
    assert_eq!(other.await, Ok(vec![3]));
    assert_eq!(connection.pending_count(), 0);
}
