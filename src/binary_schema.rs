//! Generate unary adapters alongside flatc's object API bindings.
mod model;

pub fn generate(bytes: &[u8], rust: bool) -> Result<String, String> {
    let model = model::resolve(bytes)?;
    let mut out = if rust {
        "#[derive(Debug)]\npub enum RpcError { UnknownMethod, InvalidRequest, Application(String) }\n".to_string()
    } else {
        r#"import { Builder, ByteBuffer } from "flatbuffers";
export type Unary = (route: string, data: Uint8Array) => Promise<Uint8Array>;
"#
        .to_string()
    };
    if !rust {
        for (path, alias) in model.imports {
            out.push_str(&format!("import * as fb{alias} from \"./{path}.js\";\n"));
        }
    }
    for service in model.services {
        let name = service.name;
        let mut arms = String::new();
        if rust {
            out.push_str(&format!("pub trait {name} {{\n"));
        } else {
            out.push_str(&format!(
                "export function create{name}Client(call: Unary) {{ return {{\n"
            ));
        }
        for call in service.methods {
            let route = call.route;
            if rust {
                let method = call.rust;
                let req = call.request.rust;
                let res = call.response.rust;
                out.push_str(&format!(
                    "    async fn {method}(&self, request: {req}T) -> Result<{res}T, RpcError>;\n"
                ));
                arms.push_str(&format!(
                    r#"        "{route}" => {{
            let request = flatbuffers::root::<{req}>(data)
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
                let method = call.ts;
                let req = call.request.ts;
                let res = call.response.ts;
                let table = call.response.name;
                out.push_str(&format!(
                    r#"  async {method}(request: Omit<{req}T, "pack">): Promise<{res}T> {{
    const builder = new Builder();
    const input = Object.assign(new {req}T(), request);
    builder.finish(input.pack(builder));
    const bytes = await call("{route}", builder.asUint8Array());
    return {res}.getRootAs{table}(new ByteBuffer(bytes)).unpack();
  }},
"#
                ));
            }
        }
        if rust {
            let suffix = service.dispatch;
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
