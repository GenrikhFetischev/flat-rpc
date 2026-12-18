//! Generate unary adapters alongside flatc's object API bindings.
mod layout;
mod model;
pub(crate) use model::resolve;
pub(crate) mod typescript;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Language {
    Rust,
    TypeScript,
}

impl Language {
    pub(crate) fn target(self) -> (&'static str, &'static str) {
        match self {
            Self::Rust => ("--rust", "rs"),
            Self::TypeScript => ("--ts", "ts"),
        }
    }
}

pub fn generate(bytes: &[u8], language: Language) -> Result<String, String> {
    Ok(render(&resolve(bytes)?, language))
}

pub(crate) fn render(model: &model::Model, language: Language) -> String {
    if language == Language::TypeScript {
        return typescript::generate(model, None);
    }
    let mut out = "pub use ::flat_rpc_server::Failure as RpcError;\n".to_string();
    let layout = layout::Layout::new(&model.inputs);
    layout.rust(&mut out);
    for service in &model.services {
        let name = &service.name;
        let mut arms = String::new();
        out.push_str(&format!("pub trait {name} {{\n"));
        for call in &service.methods {
            let route = &call.route;
            let method = &call.rust;
            let req = &call.request.rust;
            let index = layout.index(&call.request.ts);
            let res = &call.response.rust;
            out.push_str(&format!(
                "    async fn {method}(&self, ctx: &::flat_rpc_server::CallContext, request: {req}T) -> Result<{res}T, RpcError>;\n"
            ));
            arms.push_str(&format!(
                r#"            "{route}" => {{
                ::flat_rpc_server::verify::request(data, REQUESTS, {index})?;
                let options = ::flatbuffers::VerifierOptions {{
                    max_depth: ::flat_rpc_server::verify::MAX_DEPTH,
                    max_tables: ::flat_rpc_server::verify::MAX_RECORDS,
                    max_apparent_size: ::flat_rpc_server::verify::MAX_EXPANDED_BYTES,
                    ..Default::default()
                }};
                let request = ::flatbuffers::root_with_opts::<{req}>(&options, data)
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
        let suffix = &service.constructor_stem;
        let full = &service.qualified_name;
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
    out
}
