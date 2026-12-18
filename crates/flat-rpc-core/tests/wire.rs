use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
const GET: &[u8] = include_bytes!("../../../protocol/fixtures/get.bin");

#[test]
fn round_trip_golden_frames() {
    for (bytes, id, kind, offset) in [
        (GET, 1, Kind::Request("notes.Notes.Get"), 24),
        (
            include_bytes!("../../../protocol/fixtures/note.bin"),
            1,
            Kind::Success,
            8,
        ),
        (
            include_bytes!("../../../protocol/fixtures/exists.bin"),
            2,
            Kind::Success,
            8,
        ),
        (
            include_bytes!("../../../protocol/fixtures/error.bin"),
            3,
            Kind::Error,
            8,
        ),
    ] {
        shifted_views(bytes, |view| {
            let frame = Frame::decode(view, DEFAULT_LIMIT).unwrap();
            assert_eq!(
                frame,
                Frame {
                    id,
                    kind,
                    body: &bytes[offset..]
                }
            );
            assert_eq!(frame.encode(DEFAULT_LIMIT).unwrap(), bytes);
        });
    }
}

fn shifted_views(bytes: &[u8], mut check: impl FnMut(&[u8])) {
    for shift in cases()["shifts"].as_array().unwrap() {
        let start = shift.as_u64().unwrap() as usize;
        let mut storage = vec![0xff; start + bytes.len() + 1];
        let view = &mut storage[start..start + bytes.len()];
        view.copy_from_slice(bytes);
        check(view);
    }
}

fn cases() -> serde_json::Value {
    serde_json::from_str(include_str!("../../../protocol/fixtures/cases.json")).unwrap()
}

#[test]
fn rejects_malformed_corpus() {
    let corpus = cases();
    for n in corpus["truncateHeaderTo"].as_array().unwrap() {
        assert!(Frame::decode(&GET[..n.as_u64().unwrap() as usize], DEFAULT_LIMIT).is_err());
    }
    for case in corpus["invalid"].as_array().unwrap() {
        let mut bytes = std::fs::read(format!(
            "../../protocol/fixtures/{}.bin",
            case["base"].as_str().unwrap()
        ))
        .unwrap();
        if let Some(n) = case["keep"].as_u64() {
            bytes.truncate(n as usize);
        } else {
            let start = case["offset"].as_u64().unwrap() as usize;
            let hex = case["hex"].as_str().unwrap();
            let patch = from_hex(hex);
            bytes[start..start + patch.len()].copy_from_slice(&patch);
        }
        shifted_views(&bytes, |view| {
            assert!(Frame::decode(view, DEFAULT_LIMIT).is_err(), "{case}")
        });
    }
}

#[allow(dead_code, unused_imports)]
mod errors {
    include!("../src/errors_generated.rs");
}

#[test]
fn limits_apply_on_receive_and_send() {
    for case in cases()["boundaries"].as_array().unwrap() {
        let field = case["field"].as_str().unwrap();
        for size in case["sizes"].as_array().unwrap() {
            let n = size.as_u64().unwrap() as usize;
            let valid = n == case["limit"].as_u64().unwrap() as usize;
            let mut wire = vec![1, if field == "frame" { 2 } else { 3 }, 0, 0, 1, 0, 0, 0];
            if field == "frame" {
                wire.resize(n, 0);
            } else {
                let mut builder = flatbuffers::FlatBufferBuilder::new();
                let mut args = errors::RpcErrorArgs {
                    code: 1000,
                    ..Default::default()
                };
                match field {
                    "message" => {
                        args.message =
                            Some(builder.create_string(&("é".repeat(n / 2) + &"x".repeat(n % 2))))
                    }
                    "details" => args.details = Some(builder.create_vector(&vec![0u8; n])),
                    _ => panic!("unexpected field"),
                }
                let root = errors::RpcError::create(&mut builder, &args);
                builder.finish(root, None);
                wire.extend(builder.finished_data());
            }
            assert_eq!(
                Frame::decode(&wire, DEFAULT_LIMIT).is_ok(),
                valid,
                "{field}:{n}"
            );
            let frame = Frame {
                id: 1,
                kind: if field == "frame" {
                    Kind::Success
                } else {
                    Kind::Error
                },
                body: &wire[8..],
            };
            assert_eq!(frame.encode(DEFAULT_LIMIT).is_ok(), valid, "{field}:{n}");
        }
    }
}

#[test]
fn route_and_configured_limit_edges() {
    let route = format!("_.{}", "a".repeat(253));
    let frame = Frame {
        id: u32::MAX,
        kind: Kind::Request(&route),
        body: b"test",
    };
    let bytes = frame.encode(268).unwrap();
    assert_eq!(Frame::decode(&bytes, 268).unwrap(), frame);
    assert!(Frame::decode(&bytes, 267).is_err());
    assert!(frame.encode(267).is_err());
    for bad in [
        "A",
        ".A",
        "A.",
        "A..B",
        "A.2",
        "A.B\n",
        &format!("{route}x"),
    ] {
        assert!(Frame {
            kind: Kind::Request(bad),
            ..frame
        }
        .encode(DEFAULT_LIMIT)
        .is_err());
    }
}

#[test]
fn requests_are_increasing_per_connection() {
    for case in cases()["requests"].as_array().unwrap() {
        let mut requests = flat_rpc_core::RequestDecoder::default();
        for (i, id) in case["ids"].as_array().unwrap().iter().enumerate() {
            let mut bytes = GET.to_vec();
            let id = u32::try_from(id.as_u64().unwrap()).unwrap();
            bytes[4..8].copy_from_slice(&id.to_le_bytes());
            let result = requests.decode(&bytes, DEFAULT_LIMIT);
            if i < case["accepted"].as_u64().unwrap() as usize {
                assert_eq!(result.unwrap().id, id);
            } else {
                assert!(result.is_err());
            }
        }
    }
    for reply in ["note", "error"] {
        let bytes = std::fs::read(format!("../../protocol/fixtures/{reply}.bin")).unwrap();
        assert!(flat_rpc_core::RequestDecoder::default()
            .decode(&bytes, DEFAULT_LIMIT)
            .is_err());
    }
}

fn from_hex(hex: &str) -> Vec<u8> {
    (0..hex.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&hex[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn shifted_error_metadata() {
    let case = &cases()["metadata"];
    let bytes = from_hex(case["hex"].as_str().unwrap());
    shifted_views(&bytes, |view| {
        let frame = Frame::decode(view, DEFAULT_LIMIT).unwrap();
        assert_eq!(frame.kind, Kind::Error);
        assert_eq!(frame.encode(DEFAULT_LIMIT).unwrap(), bytes);
        let error = errors::root_as_rpc_error(frame.body).unwrap();
        assert_eq!(case["code"], error.code());
        assert_eq!(case["message"], error.message().unwrap());
        assert_eq!(case["retryAfterMs"], error.retry_after_ms());
        assert_eq!(
            case["details"],
            serde_json::json!(error.details().unwrap().bytes())
        );
    });
}
