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

use std::collections::{BTreeMap, BTreeSet};

use std::sync::Arc;

pub struct Signature {
    pub request: String,
    pub response: String,
    pub request_payload: PayloadGraph,
    pub response_payload: PayloadGraph,
}

pub struct PayloadGraph {
    root: String,
    tables: Arc<BTreeMap<String, model::Payload>>,
}

impl PayloadGraph {
    // A writer cannot send a subtree behind a field or union tag it doesn't know.
    // Follow shared wire slots and visit each pair once, even in recursive schemas.
    pub fn missing_requirements(&self, writer: &Self) -> BTreeSet<(String, u16)> {
        let mut pending = vec![(&self.root, &writer.root)];
        let mut seen = BTreeSet::new();
        let mut missing = BTreeSet::new();
        while let Some((read, write)) = pending.pop() {
            let reader = &self.tables[read];
            let source = &writer.tables[write];
            if reader.inline || !seen.insert((read, write)) {
                continue;
            }
            for field in &reader.fields {
                let other = source
                    .fields
                    .binary_search_by_key(&field.id, |f| f.id)
                    .ok()
                    .map(|i| &source.fields[i]);
                if field.required && !other.is_some_and(|f| f.required) {
                    missing.insert((reader.qualified_name.clone(), field.id));
                }
                let Some(other) = other else { continue };
                if let (Some(a), Some(b)) = (&field.nested, &other.nested) {
                    pending.push((a, b));
                }
                for variant in &field.variants {
                    if let Some(peer) = other.variants.iter().find(|v| v.tag == variant.tag) {
                        pending.push((&variant.table, &peer.table));
                    }
                }
            }
        }
        missing
    }
}

pub fn signatures(bytes: &[u8]) -> Result<BTreeMap<String, Signature>, String> {
    let model = model::resolve_contract(bytes)?;
    let mut routes = BTreeMap::new();
    let inputs = Arc::new(model.inputs);
    let outputs = Arc::new(model.outputs);
    for method in model
        .services
        .into_iter()
        .flat_map(|service| service.methods)
    {
        routes.insert(
            method.route,
            Signature {
                request: method.request.qualified_name,
                response: method.response.qualified_name,
                request_payload: PayloadGraph {
                    root: method.request.ts,
                    tables: inputs.clone(),
                },
                response_payload: PayloadGraph {
                    root: method.response.ts,
                    tables: outputs.clone(),
                },
            },
        );
    }
    Ok(routes)
}

pub(crate) fn render(model: &model::Model, language: Language) -> String {
    if language == Language::TypeScript {
        return typescript::generate(model, None);
    }
    server(model, "::flat_rpc_server")
}

fn verifier_options(path: &str) -> String {
    format!(
        r#"let options = ::flatbuffers::VerifierOptions {{
                    max_depth: {path}::MAX_DEPTH,
                    max_tables: {path}::MAX_RECORDS,
                    max_apparent_size: {path}::MAX_EXPANDED_BYTES,
                    ..::std::default::Default::default()
                }};"#
    )
}

pub(crate) fn server(model: &model::Model, runtime: &str) -> String {
    let mut out = format!("pub use {runtime}::Failure as RpcError;\n");
    let options = verifier_options(&format!("{runtime}::verify"));
    let layout = layout::Layout::new(&model.inputs);
    layout.rust(&mut out, "REQUESTS", &format!("{runtime}::verify"));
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
                "    async fn {method}(&self, ctx: &{runtime}::CallContext, request: {req}T) -> Result<{res}T, RpcError>;\n"
            ));
            arms.push_str(&format!(
                r#"            "{route}" => {{
                {runtime}::verify::request(data, REQUESTS, {index})?;
                {options}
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
pub fn {suffix}_service(handler: &impl {name}) -> {runtime}::Service<'_> {{
    {runtime}::Service::new("{full}", async move |ctx, data| {{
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

pub(crate) fn runtime_path(path: &str) -> Result<String, String> {
    let path = path.strip_prefix("::").unwrap_or(path);
    if !path.split("::").all(model::rust_ident) {
        return Err("invalid Rust runtime path".into());
    }
    Ok(format!("::{path}"))
}

pub(crate) fn client(model: &model::Model, runtime: &str, both: bool) -> Result<String, String> {
    use convert_case::{Case, Casing};
    use std::fmt::Write;
    let mut out = format!("#[derive(Clone)]\npub struct Client({runtime}::Connection);\n");
    let layout = layout::Layout::new(&model.outputs);
    layout.rust(&mut out, "RESPONSES", &format!("{runtime}::wire::verify"));
    let options = verifier_options("verify");
    let reserved: std::collections::BTreeSet<_> = model
        .services
        .iter()
        .filter(|_| both)
        .map(|s| s.name.as_str())
        .collect();
    let mut accessors = std::collections::BTreeSet::new();
    let mut aggregate=format!("impl Client {{\n pub fn new(connection: {runtime}::Connection)->Self {{ Self(connection) }}\n");
    for service in &model.services {
        let stem = model::service_stem(&service.name);
        let name = format!("{stem}Client");
        let accessor = stem.to_case(Case::Snake);
        if !accessors.insert(accessor.clone())
            || !model::rust_ident(&accessor)
            || accessor == "new"
            || service.methods.iter().any(|m| m.rust == "new")
            || reserved.contains(name.as_str())
            || reserved.contains("Client")
        {
            return Err(format!("Rust client name collision for {}", service.name));
        }
        writeln!(
            aggregate,
            " pub fn {accessor}(&self)->{name} {{ {name}::new(self.0.clone()) }}"
        )
        .unwrap();
        writeln!(out,"#[derive(Clone)]\npub struct {name}({runtime}::Connection);\nimpl {name} {{\n pub fn new(connection: {runtime}::Connection)->Self {{Self(connection)}}").unwrap();
        for call in &service.methods {
            let method = &call.rust;
            let req = &call.request.rust;
            let res = &call.response.rust;
            let route = &call.route;
            let index = layout.index(&call.response.ts);
            writeln!(out,r#" pub fn {method}(&self, request: impl ::std::borrow::Borrow<{req}T>) -> {runtime}::client::Call<'static,{res}T> {{
    let mut builder=::flatbuffers::FlatBufferBuilder::new();
    let offset=request.borrow().pack(&mut builder);
    builder.finish(offset,None);
    self.0.typed_call("{route}",builder.finished_data().to_vec(),|data| {{
        use {runtime}::wire::verify;
        if !verify::valid(&data, RESPONSES, {index}) {{
            return Err({runtime}::ClientError::InvalidResponse);
        }}
        {options}
        ::flatbuffers::root_with_opts::<{res}>(&options, &data)
            .map_err(|_| {runtime}::ClientError::InvalidResponse)
            .map(|table| table.unpack())
    }})
 }}"#).unwrap();
        }
        out.push_str("}\n");
    }
    out.push_str(&aggregate);
    out.push_str("}\n");
    Ok(out)
}
