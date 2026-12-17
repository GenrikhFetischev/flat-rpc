//! Generate unary adapters alongside flatc's object API bindings.
mod model;
mod typescript;

pub fn generate(bytes: &[u8], rust: bool) -> Result<String, String> {
    let model = model::resolve(bytes)?;
    if !rust {
        return Ok(typescript::generate(&model));
    }
    let mut out = "pub use ::flat_rpc_server::Failure as RpcError;\n".to_string();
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
                "    async fn {method}(&self, ctx: &::flat_rpc_server::CallContext, request: {req}T) -> Result<{res}T, RpcError>;\n"
            ));
            arms.push_str(&format!(
                r#"            "{route}" => {{
                let request = ::flatbuffers::root::<{req}>(data)
                    .map_err(|_| RpcError::InvalidRequest)?.unpack();
                let response = handler.{method}(ctx, request).await?;
                let mut builder = ::flatbuffers::FlatBufferBuilder::new();
                let offset = response.pack(&mut builder);
                builder.finish(offset, None);
                Ok(builder.finished_data().to_vec())
            }}
"#
            ));
        }
        let suffix = service.constructor_stem;
        let full = service.qualified_name;
        out.push_str(&format!(
            r#"}}
pub fn {suffix}_service(handler: &impl {name}) -> ::flat_rpc_server::Service<'_> {{
    ::flat_rpc_server::Service::new("{full}", async move |ctx, data| {{
        match ctx.route() {{
{arms}            _ => Err(RpcError::UnknownMethod),
        }}
    }})
}}
"#
        ));
    }
    Ok(out)
}
