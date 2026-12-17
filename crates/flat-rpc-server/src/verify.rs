//! Schema checks that complement flatc's generated Verifiable implementation.
//! Only the generated layout is trusted. All positions are relative to the body.
use crate::Failure;

pub const MAX_DEPTH: usize = 64;
pub const MAX_RECORDS: usize = 65536;
pub const MAX_EXPANDED_BYTES: usize = 8 << 20;

pub struct Record {
    pub size: usize,
    pub align: usize,
    pub fields: &'static [Field],
}

pub struct Field {
    pub slot: usize,
    pub required: bool,
    pub vector: bool,
    pub kind: Kind,
}

#[derive(Clone, Copy)]
pub enum Kind {
    Scalar(usize),
    Bool,
    Bytes,
    String,
    Enum(usize, bool, &'static [i64]),
    Object(usize),
    Union(&'static [(u8, usize)]),
}

struct Reader<'a> {
    data: &'a [u8],
    layout: &'static [Record],
    budget: usize,
    records: usize,
    elements: usize,
    fields: usize,
}

pub fn request(data: &[u8], layout: &'static [Record], root: usize) -> Result<(), Failure> {
    let mut reader = Reader {
        data,
        layout,
        budget: MAX_EXPANDED_BYTES,
        records: MAX_RECORDS,
        fields: 1 << 20,
        elements: 262144,
    };
    reader
        .pointer(0)
        .and_then(|base| reader.record(root, base, 1))
        .ok_or(Failure::InvalidRequest)
}

impl Reader<'_> {
    fn number<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.data.get(at..at.checked_add(N)?)?.try_into().ok()
    }
    fn u16(&self, at: usize) -> Option<usize> {
        Some(u16::from_le_bytes(self.number(at)?) as usize)
    }
    fn u32(&self, at: usize) -> Option<usize> {
        Some(u32::from_le_bytes(self.number(at)?) as usize)
    }
    fn pointer(&self, at: usize) -> Option<usize> {
        let delta = self.u32(at)?;
        if !(4..=0x7fff_ffff).contains(&delta) || delta % 4 != 0 {
            return None;
        }
        let target = at.checked_add(delta)?;
        self.number::<4>(target)?;
        Some(target)
    }
    fn span(&mut self, at: usize, len: usize, align: usize) -> Option<()> {
        self.budget = self.budget.checked_sub(len)?;
        (at.is_multiple_of(align) && at.checked_add(len)? <= self.data.len()).then_some(())
    }
    fn dimensions(&self, kind: Kind) -> (usize, usize) {
        let width = match kind {
            Kind::Scalar(n) | Kind::Enum(n, _, _) => n,
            Kind::Bool | Kind::Bytes => 1,
            Kind::Object(i) if self.layout[i].size > 0 => {
                return (self.layout[i].size, self.layout[i].align)
            }
            _ => 4,
        };
        (width, width)
    }
    fn item(&mut self, kind: Kind, at: usize, depth: usize) -> Option<()> {
        match kind {
            Kind::Object(i) => {
                let pos = if self.layout[i].size > 0 {
                    at
                } else {
                    self.pointer(at)?
                };
                self.record(i, pos, depth + 1)?;
            }
            Kind::String => {
                let pos = self.pointer(at)?;
                let len = self.u32(pos)?;
                self.span(pos + 4, len.checked_add(1)?, 1)?;
                // The generated verifier checks the terminator and UTF-8.
            }
            Kind::Bool if *self.data.get(at)? > 1 => return None,
            Kind::Enum(width, signed, values) => {
                let value = match (width, signed) {
                    (1, true) => *self.data.get(at)? as i8 as i64,
                    (1, false) => *self.data.get(at)? as i64,
                    (2, true) => self.u16(at)? as i16 as i64,
                    (2, false) => self.u16(at)? as i64,
                    (4, true) => self.u32(at)? as i32 as i64,
                    (4, false) => self.u32(at)? as i64,
                    _ => return None,
                };
                if values.binary_search(&value).is_err() {
                    return None;
                }
            }
            _ => {}
        }
        Some(())
    }

    fn record(&mut self, index: usize, base: usize, depth: usize) -> Option<()> {
        if depth > MAX_DEPTH {
            return None;
        }
        self.records = self.records.checked_sub(1)?;
        let schema = &self.layout[index];
        let inline = schema.size > 0;
        let (vt, len, size) = if inline {
            (0, 0, schema.size)
        } else {
            let delta = i32::from_le_bytes(self.number(base)?);
            let vt = usize::try_from(base as i64 - i64::from(delta)).ok()?;
            let len = self.u16(vt)?;
            let size = self.u16(vt + 2)?;
            if vt < 4
                || !(4..=0x7fff).contains(&len)
                || len % 2 != 0
                || !(4..=0x7fff).contains(&size)
            {
                return None;
            }
            self.span(vt, len, 2)?;
            if vt + len > base && base + size > vt {
                return None;
            }
            (vt, len, size)
        };
        self.span(base, size, schema.align)?;
        self.fields = self.fields.checked_sub(schema.fields.len())?;
        for field in schema.fields {
            let slot = |key| {
                if key < len {
                    self.u16(vt + key)
                } else {
                    Some(0)
                }
            };
            let off = if inline {
                field.slot
            } else {
                slot(field.slot)?
            };
            if let Kind::Union(cases) = field.kind {
                let tag = slot(field.slot.checked_sub(2)?)?;
                if off == 0 && tag == 0 && !field.required {
                    continue;
                }
                if tag < 4 || tag >= size || off < 4 || off + 4 > size || off % 4 != 0 {
                    return None;
                }
                let id = self.data[base + tag];
                let (_, child) = cases.iter().find(|(k, _)| *k == id)?;
                self.record(*child, self.pointer(base + off)?, depth + 1)?;
                continue;
            }
            if !inline && off == 0 {
                if field.required {
                    return None;
                }
                continue;
            }
            let (width, align) = self.dimensions(field.kind);
            let (len, alignment) = if field.vector { (4, 4) } else { (width, align) };
            if (!inline && off < 4) || off + len > size || !(base + off).is_multiple_of(alignment) {
                return None;
            }
            let at = base + off;
            if !field.vector {
                self.item(field.kind, at, depth)?;
                continue;
            }
            let target = self.pointer(at)?;
            let count = self.u32(target)?;
            self.span(target + 4, count.checked_mul(width)?, align)?;
            if matches!(field.kind, Kind::Bytes) {
                continue;
            }
            self.elements = self.elements.checked_sub(count)?;
            if !matches!(field.kind, Kind::Scalar(_)) {
                for i in 0..count {
                    self.item(field.kind, target + 4 + i * width, depth)?;
                }
            }
        }
        Some(())
    }
}
