//! Emit verification metadata in the same field order for both peers.
use super::model::{Field, Payload};
use flatbuffers_reflection::reflection::BaseType as T;
use std::{collections::BTreeMap, fmt::Write};

pub struct Layout<'a> {
    records: &'a BTreeMap<String, Payload>,
    indices: BTreeMap<&'a str, usize>,
}

impl<'a> Layout<'a> {
    pub fn new(records: &'a BTreeMap<String, Payload>) -> Self {
        let indices = records
            .keys()
            .enumerate()
            .map(|(i, k)| (k.as_str(), i))
            .collect();
        Self { records, indices }
    }

    pub fn index(&self, name: &str) -> usize {
        self.indices[name]
    }

    fn kind(&self, field: &Field) -> (String, String) {
        let width = match field.kind {
            T::Byte | T::UByte => 1,
            T::Short | T::UShort => 2,
            T::Long | T::ULong | T::Double => 8,
            _ => 4,
        };
        if let Some(target) = &field.nested {
            let index = self.index(target);
            return (
                format!("Object({index})"),
                format!("kind: \"object\", index: {index}"),
            );
        }
        if !field.variants.is_empty() {
            let cases: Vec<_> = field
                .variants
                .iter()
                .map(|v| (v.tag, self.index(&v.table)))
                .collect();
            let pairs: Vec<_> = cases
                .iter()
                .map(|&(tag, index)| [tag, index as i64])
                .collect();
            return (
                format!("Union(&{cases:?})"),
                format!("kind: \"union\", cases: {pairs:?}"),
            );
        }
        if !field.enum_values.is_empty() {
            let signed = matches!(field.kind, T::Byte | T::Short | T::Int);
            let mut values = field.enum_values.clone();
            values.sort_unstable();
            return (
                format!("Enum({width}, {signed}, &{values:?})"),
                format!(
                    "kind: \"enum\", width: {width}, signed: {signed}, values: new Set({values:?})"
                ),
            );
        }
        match field.kind {
            T::String => ("String".into(), "kind: \"string\"".into()),
            T::Bool => ("Bool".into(), "kind: \"bool\"".into()),
            T::UByte if field.vector => (
                "Bytes".into(),
                "kind: \"scalar\", width: 1, bytes: true".into(),
            ),
            _ => (
                format!("Scalar({width})"),
                format!("kind: \"scalar\", width: {width}"),
            ),
        }
    }

    pub fn rust(&self, out: &mut String) {
        out.push_str("const REQUESTS: &[::flat_rpc_server::verify::Record] = &[\n");
        for record in self.records.values() {
            writeln!(
                out,
                "  ::flat_rpc_server::verify::Record {{ size: {}, align: {}, fields: &[",
                record.size, record.align
            )
            .unwrap();
            for f in &record.fields {
                writeln!(out,"    ::flat_rpc_server::verify::Field {{ slot: {}, required: {}, vector: {}, kind: ::flat_rpc_server::verify::Kind::{} }},",f.offset,f.required,f.vector,self.kind(f).0).unwrap();
            }
            out.push_str("  ] },\n");
        }
        out.push_str("];\n");
    }

    pub fn typescript(&self, out: &mut String, role: super::typescript::CodecRole) {
        if role == super::typescript::CodecRole::Responder {
            out.push_str("import { verifyRequest, type Layout } from \"flat-rpc/verify\";\nconst requests: Layout = [\n");
        } else {
            out.push_str("import { verifyResponse, type Layout } from \"flat-rpc/verify\";\nconst responses: Layout = [\n");
        }
        for record in self.records.values() {
            writeln!(
                out,
                "  {{ size: {}, align: {}, fields: [",
                record.size, record.align
            )
            .unwrap();
            for f in &record.fields {
                writeln!(
                    out,
                    "    {{ slot: {}, required: {}, vector: {}, {} }},",
                    f.offset,
                    f.required,
                    f.vector,
                    self.kind(f).1
                )
                .unwrap();
            }
            out.push_str("  ] },\n");
        }
        out.push_str("];\n");
    }
}
