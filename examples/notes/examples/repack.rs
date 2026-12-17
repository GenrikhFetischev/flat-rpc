//! Test peer for conformance.mjs. The test cases define the expected table for each call.
#[allow(clippy::derivable_impls, clippy::extra_unused_lifetimes)]
#[path = "../generated/schema_generated.rs"]
mod schema;

#[allow(dead_code, unused_imports, clippy::derivable_impls)]
#[path = "../generated/errors_generated.rs"]
mod errors;

use flat_rpc_core::{Frame, Kind, DEFAULT_LIMIT};
use schema::notes::{Note, NoteKey, NoteStatus};
use std::io::{self, Read, Write};

fn main() {
    let mut input = Vec::new();
    io::stdin().read_to_end(&mut input).unwrap();
    let frame = Frame::decode(&input, DEFAULT_LIMIT).unwrap();
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    macro_rules! repack {
        ($table:ty) => {{
            let value = flatbuffers::root::<$table>(frame.body).unwrap().unpack();
            let root = value.pack(&mut builder);
            builder.finish(root, None);
        }};
    }
    match (frame.kind, frame.id) {
        (Kind::Request("notes.Notes.Get"), 0x12345678) => repack!(NoteKey),
        (Kind::Success, 0x12345678) => repack!(Note),
        (Kind::Success, u32::MAX) => repack!(NoteStatus),
        (Kind::Error, 0x80000001) => repack!(errors::RpcError),
        pair => panic!("unexpected frame kind or call ID {pair:?}"),
    }
    let output = Frame {
        body: builder.finished_data(),
        ..frame
    }
    .encode(DEFAULT_LIMIT)
    .unwrap();
    io::stdout().write_all(&output).unwrap();
}
