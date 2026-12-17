//! Generate unary adapters alongside flatc's object API bindings.
use convert_case::{Case, Casing};
use flatbuffers_reflection::reflection;
use std::collections::BTreeSet;

pub fn generate(bytes: &[u8], rust: bool) -> Result<String, String> {
    if bytes.len() < 8 || !reflection::schema_buffer_has_identifier(bytes) {
        return Err("expected a BFBS file from flatc -b --schema".into());
    }
    let schema = reflection::root_as_schema(bytes).map_err(|e| e.to_string())?;
    let services = schema
        .services()
        .filter(|v| !v.is_empty())
        .ok_or("missing rpc_service")?;
    let mut out = if rust {
        "#[derive(Debug)]\npub enum RpcError { UnknownMethod, InvalidRequest, Application(String) }\n".to_string()
    } else {
        r#"import { Builder, ByteBuffer } from "flatbuffers";
import * as fb from "./schema.js";
export type Unary = (route: string, data: Uint8Array) => Promise<Uint8Array>;
"#
        .to_string()
    };
    let mut names = BTreeSet::new();
    for service in services {
        let full = service.name();
        let (ns, name) = full.rsplit_once('.').unwrap_or(("", full));
        if ns.contains('.')
            || ns != ns.to_case(Case::Snake)
            || !names.insert(name.to_case(Case::Snake))
        {
            return Err(format!(
                "expected unique service names and one snake_case namespace: {full}"
            ));
        }
        let mut methods = BTreeSet::new();
        let mut arms = String::new();
        let prefix = if ns.is_empty() {
            "fb".to_owned()
        } else {
            format!("fb.{ns}")
        };
        let module = if ns.is_empty() {
            "crate::schema::".into()
        } else {
            format!("crate::schema::{ns}::")
        };
        if rust {
            out.push_str(&format!("pub trait {name} {{\n"));
        } else {
            out.push_str(&format!(
                "export function create{name}Client(call: Unary) {{ return {{\n"
            ));
        }
        for call in service.calls().ok_or("empty service")? {
            let route = format!("{full}.{}", call.name());
            if call
                .attributes()
                .is_some_and(|attrs| attrs.iter().any(|a| a.key() == "streaming"))
            {
                return Err(format!("streaming is unsupported: {route}"));
            }
            let table = |obj: reflection::Object<'_>| {
                let (scope, ty) = obj.name().rsplit_once('.').unwrap_or(("", obj.name()));
                if scope != ns || obj.is_struct() {
                    return Err(format!("expected a local table for {route}"));
                }
                Ok(ty.to_owned())
            };
            let req = table(call.request())?;
            let res = table(call.response())?;
            let method = call
                .name()
                .to_case(if rust { Case::Snake } else { Case::Camel });
            if !methods.insert(method.clone()) {
                return Err(format!("duplicate generated method: {route}"));
            }
            if rust {
                out.push_str(&format!("    async fn {method}(&self, request: {module}{req}T) -> Result<{module}{res}T, RpcError>;\n"));
                arms.push_str(&format!(
                    r#"        "{route}" => {{
            let request = flatbuffers::root::<{module}{req}>(data)
                .map_err(|_| RpcError::InvalidRequest)?.unpack();
            let response = handler.{method}(request).await?;
            let mut builder = flatbuffers::FlatBufferBuilder::new();
            let offset = response.pack(&mut builder);
            builder.finish(offset, None);
            Ok(builder.finished_data().to_vec())
        }}
"#
                ));
            } else {
                out.push_str(&format!(
                    r#"  async {method}(request: Omit<{prefix}.{req}T, "pack">): Promise<{prefix}.{res}T> {{
    const builder = new Builder();
    const input = Object.assign(new {prefix}.{req}T(), request);
    builder.finish(input.pack(builder));
    const bytes = await call("{route}", builder.asUint8Array());
    return {prefix}.{res}.getRootAs{res}(new ByteBuffer(bytes)).unpack();
  }},
"#
                ));
            }
        }
        if rust {
            let suffix = name.to_case(Case::Snake);
            out.push_str(&format!(r#"}}
pub async fn dispatch_{suffix}(handler: &impl {name}, route: &str, data: &[u8]) -> Result<Vec<u8>, RpcError> {{
    match route {{
{arms}        _ => Err(RpcError::UnknownMethod),
    }}
}}
"#));
        } else {
            out.push_str("}; }\n");
        }
    }
    Ok(out)
}
