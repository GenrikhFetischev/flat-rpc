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
        let frame = Frame::decode(bytes, DEFAULT_LIMIT).unwrap();
        assert_eq!(
            frame,
            Frame {
                id,
                kind,
                body: &bytes[offset..]
            }
        );
        assert_eq!(frame.encode(DEFAULT_LIMIT).unwrap(), bytes);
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
            for i in (0..hex.len()).step_by(2) {
                bytes[start + i / 2] = u8::from_str_radix(&hex[i..i + 2], 16).unwrap();
            }
        }
        assert!(Frame::decode(&bytes, DEFAULT_LIMIT).is_err(), "{case}");
    }
}

#[allow(dead_code, unused_imports)]
mod errors {
    include!(concat!(env!("OUT_DIR"), "/errors_generated.rs"));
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
