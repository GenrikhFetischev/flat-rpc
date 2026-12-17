//! Generate unary adapters alongside flatc's object API bindings.
mod model;
mod typescript;

pub fn generate(bytes: &[u8], rust: bool) -> Result<String, String> {
    let model = model::resolve(bytes)?;
    if !rust {
        return Ok(typescript::generate(&model));
    }
    let mut out = "#[derive(Debug)]\npub enum RpcError { UnknownMethod, InvalidRequest, Application(String) }\n".to_string();
    for service in model.services {
        let name = service.name;
        let mut arms = String::new();
        out.push_str(&format!("pub trait {name} {{\n"));
        for call in service.methods {
            let route = call.route;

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
        }
        let suffix = service.dispatch;
        out.push_str(&format!(r#"}}
pub async fn dispatch_{suffix}(handler: &impl {name}, route: &str, data: &[u8]) -> Result<Vec<u8>, RpcError> {{
    match route {{
{arms}        _ => Err(RpcError::UnknownMethod),
    }}
}}
"#));
    }
    Ok(out)
}
