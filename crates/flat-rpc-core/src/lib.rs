//! Transport-independent v1 frame boundaries. Application tables are verified by dispatch.
pub mod verify;
pub const DEFAULT_LIMIT: usize = 1 << 20;

#[derive(Debug, PartialEq, Eq, Clone, Copy)]
pub enum Kind<'a> {
    Request(&'a str),
    Success,
    Error,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Frame<'a> {
    pub id: u32,
    pub kind: Kind<'a>,
    pub body: &'a [u8],
}

#[derive(Debug, PartialEq, Eq)]
pub enum InvalidFrame {
    TooLarge,
    Header,
    Route,
    ErrorBody,
}

#[allow(dead_code, unused_imports)]
mod errors {
    include!("errors_generated.rs");
}

impl<'a> Frame<'a> {
    fn validate(&self) -> Result<(), InvalidFrame> {
        use InvalidFrame::*;
        if self.id == 0 {
            return Err(Header);
        }
        match self.kind {
            Kind::Request(route) => {
                if route.len() > 255
                    || !route.contains('.')
                    || !route.split('.').all(|segment| {
                        let mut chars = segment.bytes();
                        chars
                            .next()
                            .is_some_and(|c| c == b'_' || c.is_ascii_alphabetic())
                            && chars.all(|c| c == b'_' || c.is_ascii_alphanumeric())
                    })
                {
                    return Err(Route);
                }
            }
            Kind::Error => {
                let error = errors::root_as_rpc_error(self.body).map_err(|_| ErrorBody)?;
                if error.message().is_some_and(|s| s.len() > 4096)
                    || error.details().is_some_and(|d| d.len() > 65536)
                {
                    return Err(ErrorBody);
                }
            }
            Kind::Success => {}
        }
        Ok(())
    }

    pub fn decode(bytes: &'a [u8], limit: usize) -> Result<Self, InvalidFrame> {
        use InvalidFrame::*;
        if bytes.len() > limit {
            return Err(TooLarge);
        }
        let [1, tag, lo, hi, a, b, c, d, rest @ ..] = bytes else {
            return Err(Header);
        };
        let id = u32::from_le_bytes([*a, *b, *c, *d]);
        let n = u16::from_le_bytes([*lo, *hi]) as usize;
        if n > 255 || (*tag != 1 && n != 0) {
            return Err(Route);
        }
        let (prefix, body) = rest.split_at_checked(n.next_multiple_of(8)).ok_or(Route)?;
        if prefix[n..].iter().any(|b| *b != 0) {
            return Err(Route);
        }
        let kind = match tag {
            1 => Kind::Request(std::str::from_utf8(&prefix[..n]).map_err(|_| Route)?),
            2 => Kind::Success,
            3 => Kind::Error,
            _ => return Err(Header),
        };
        let frame = Self { id, kind, body };
        frame.validate()?;
        Ok(frame)
    }

    pub fn encode(&self, limit: usize) -> Result<Vec<u8>, InvalidFrame> {
        if self.body.len() > limit {
            return Err(InvalidFrame::TooLarge);
        }
        self.validate()?;
        let (tag, route) = match self.kind {
            Kind::Request(route) => (1, route),
            Kind::Success => (2, ""),
            Kind::Error => (3, ""),
        };
        let start = 8 + route.len().next_multiple_of(8);
        if start + self.body.len() > limit {
            return Err(InvalidFrame::TooLarge);
        }
        let mut bytes = Vec::with_capacity(start + self.body.len());
        bytes.extend([1, tag]);
        bytes.extend((route.len() as u16).to_le_bytes());
        bytes.extend(self.id.to_le_bytes());
        bytes.extend(route.as_bytes());
        bytes.resize(start, 0);
        bytes.extend(self.body);
        Ok(bytes)
    }
}

/// Encode a v1 error with a caller-visible message.
pub fn encode_error(
    id: u32,
    code: u16,
    message: &str,
    limit: usize,
) -> Result<Vec<u8>, InvalidFrame> {
    if message.len() > 4096 {
        return Err(InvalidFrame::ErrorBody);
    }
    let mut builder = flatbuffers::FlatBufferBuilder::new();
    let message = builder.create_string(message);
    let error = errors::RpcError::create(
        &mut builder,
        &errors::RpcErrorArgs {
            code,
            message: Some(message),
            ..Default::default()
        },
    );
    builder.finish(error, None);
    Frame {
        id,
        kind: Kind::Error,
        body: builder.finished_data(),
    }
    .encode(limit)
}

/// One per responder connection. Close the connection on any decode failure.
#[derive(Default)]
pub struct RequestDecoder {
    highest: u32,
}

impl RequestDecoder {
    pub fn decode<'a>(&mut self, bytes: &'a [u8], limit: usize) -> Result<Frame<'a>, InvalidFrame> {
        let frame = Frame::decode(bytes, limit)?;
        if !matches!(frame.kind, Kind::Request(_)) || frame.id <= self.highest {
            return Err(InvalidFrame::Header);
        }
        self.highest = frame.id;
        Ok(frame)
    }
}

/// Read v1 error metadata after decoding an error frame.
pub use errors::root_as_rpc_error;
