use convert_case::{Case, Casing};
use flatbuffers_reflection::reflection;
use std::collections::BTreeMap;

pub struct Model {
    pub source_files: Vec<String>,
    pub services: Vec<Service>,
    pub outputs: BTreeMap<String, Payload>,
    pub inputs: BTreeMap<String, Payload>,
    pub imports: BTreeMap<String, usize>,
}

#[derive(Default)]
pub struct Payload {
    pub qualified_name: String,
    pub size: usize,
    pub align: usize,
    pub fields: Vec<Field>,
    pub inline: bool,
}

pub struct Variant {
    pub tag: i64,
    pub name: String,
    pub table: String,
}

pub struct Field {
    pub id: u16,
    pub inline: bool,
    pub offset: u16,
    pub variants: Vec<Variant>,
    pub enum_values: Vec<i64>,
    pub name: String,
    pub required: bool,
    pub nested: Option<String>,
    pub vector: bool,
    pub kind: reflection::BaseType,
    pub optional: bool,
}

pub(super) fn service_stem(name: &str) -> &str {
    name.strip_suffix("Service")
        .filter(|base| !base.is_empty())
        .unwrap_or(name)
}

pub struct Service {
    pub qualified_name: String,
    pub name: String,
    pub constructor_stem: String,
    pub client: String,
    pub methods: Vec<Method>,
}

pub struct Method {
    pub route: String,
    pub rust: String,
    pub ts: String,
    pub request: Table,
    pub response: Table,
}

pub struct Table {
    pub qualified_name: String,
    pub name: String,
    pub rust: String,
    pub ts: String,
}

fn ident(value: &str) -> bool {
    let mut chars = value.bytes();
    chars
        .next()
        .is_some_and(|c| c == b'_' || c.is_ascii_alphabetic())
        && chars.all(|c| c == b'_' || c.is_ascii_alphanumeric())
}

pub(super) fn rust_ident(name: &str) -> bool {
    ident(name) && !"_ as break const continue crate else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while async await dyn abstract become box do final macro override priv typeof unsized virtual yield try gen".split_whitespace().any(|k| k == name)
}

// flatc's TS namespace filenames keep consecutive capitals and digits together.
fn ts_segment(part: &str) -> String {
    let mut result = String::new();
    let mut lower = false;
    for c in part.chars() {
        if lower && c.is_ascii_uppercase() {
            result.push('-');
        }
        result.push(if c == '_' {
            '-'
        } else {
            c.to_ascii_lowercase()
        });
        lower = c.is_ascii_lowercase() || c.is_ascii_digit();
    }
    result
}

fn table(
    obj: reflection::Object<'_>,
    route: &str,
    imports: &mut BTreeMap<String, usize>,
) -> Result<Table, String> {
    let (namespace, name) = obj.name().rsplit_once('.').unwrap_or(("", obj.name()));
    if !rust_ident(name) || !obj.name().split('.').all(ident) {
        return Err(format!("invalid table name {} for {route}", obj.name()));
    }
    let mut rust = String::from("crate::schema::");
    let path = if namespace.is_empty() {
        "schema".to_owned()
    } else {
        for part in namespace.split('.') {
            let module = part.to_case(Case::Snake);
            if !rust_ident(&module)
                || module.replace('_', "") != part.to_ascii_lowercase().replace('_', "")
            {
                return Err(format!("unsupported namespace {namespace} for {route}"));
            }
            rust.push_str(&module);
            rust.push_str("::");
        }
        namespace
            .split('.')
            .map(ts_segment)
            .collect::<Vec<_>>()
            .join("/")
    };
    rust.push_str(name);
    let next = imports.len();
    let alias = imports.entry(path).or_insert(next);
    Ok(Table {
        qualified_name: obj.name().into(),
        name: name.into(),
        rust,
        ts: format!("fb{alias}.{name}"),
    })
}

fn payload(
    obj: reflection::Object<'_>,
    schema: reflection::Schema<'_>,
    route: &str,
    imports: &mut BTreeMap<String, usize>,
    tables: &mut BTreeMap<String, Payload>,
) -> Result<Table, String> {
    use reflection::BaseType;
    let binding = table(obj, route, imports)?;
    if tables.contains_key(&binding.ts) {
        return Ok(binding);
    }
    // Register before descending so recursive tables share one converter.
    tables.insert(binding.ts.clone(), Payload::default());
    let mut fields = Vec::new();
    let mut names = std::collections::BTreeSet::new();
    for field in obj.fields().iter().filter(|f| !f.deprecated()) {
        let ty = field.type_();
        let vector = ty.base_type() == BaseType::Vector;
        let kind = if vector { ty.element() } else { ty.base_type() };
        let location = format!("{route}: {}.{}", obj.name(), field.name());
        if matches!(kind, BaseType::Array | BaseType::Vector64) {
            return Err(format!(
                "{location}: unsupported fixed array or 64-bit vector"
            ));
        }
        if vector && matches!(kind, BaseType::UType | BaseType::Union) {
            return Err(format!("{location}: unsupported vector of unions"));
        }
        if kind == BaseType::UType {
            // Expose the discriminator and payload as one tagged union.
            continue;
        }
        let object = |index: i32| {
            let index = index as usize;
            if index >= schema.objects().len() {
                return Err(format!("{location}: unresolved table"));
            }
            Ok(schema.objects().get(index))
        };
        let mut inline = false;
        let mut variants = Vec::new();
        let mut enum_values = Vec::new();
        let nested = if kind == BaseType::Obj {
            let child = object(ty.index())?;
            inline = child.is_struct();
            Some(payload(child, schema, route, imports, tables)?.ts)
        } else {
            if ty.index() >= 0 || kind == BaseType::Union {
                let index = ty.index() as usize;
                if index >= schema.enums().len() {
                    return Err(format!("{location}: unresolved enum"));
                }
                let enumeration = schema.enums().get(index);
                if enumeration
                    .attributes()
                    .is_some_and(|attrs| attrs.iter().any(|a| a.key() == "bit_flags"))
                {
                    return Err(format!(
                        "{location}: unsupported bit_flags enum {}",
                        enumeration.name()
                    ));
                }
                if matches!(kind, BaseType::Long | BaseType::ULong) {
                    return Err(format!(
                        "{location}: unsupported 64-bit enum {}",
                        enumeration.name()
                    ));
                }
                for item in enumeration.values() {
                    if kind != BaseType::Union {
                        enum_values.push(item.value());
                        continue;
                    }
                    if item.value() == 0 {
                        continue;
                    }
                    let ty = item
                        .union_type()
                        .filter(|ty| ty.base_type() == BaseType::Obj)
                        .ok_or_else(|| {
                            format!("{location}: unsupported union variant {}", item.name())
                        })?;
                    let child = object(ty.index())?;
                    if child.is_struct() || !ident(item.name()) {
                        return Err(format!(
                            "{location}: unsupported union variant {}",
                            item.name()
                        ));
                    }
                    variants.push(Variant {
                        name: item.name().into(),
                        tag: item.value(),
                        table: payload(child, schema, route, imports, tables)?.ts,
                    });
                }
                if kind == BaseType::Union && variants.is_empty() {
                    return Err(format!("{location}: empty union"));
                }
            }
            None
        };
        let name = ts_segment(field.name()).to_case(Case::Camel);
        if !ident(field.name()) || !ident(&name) || name == "pack" || !names.insert(name.clone()) {
            return Err(format!("unsupported field for {route}: {}", field.name()));
        }
        fields.push((
            field.id(),
            Field {
                id: field.id(),
                name,
                inline,
                offset: field.offset(),
                variants,
                enum_values,
                required: field.required() || obj.is_struct(),
                nested,
                vector,
                kind,
                optional: field.optional(),
            },
        ));
    }
    fields.sort_by_key(|(id, _)| *id);
    tables.insert(
        binding.ts.clone(),
        Payload {
            qualified_name: obj.name().into(),
            fields: fields.into_iter().map(|(_, f)| f).collect(),
            inline: obj.is_struct(),
            size: if obj.is_struct() {
                obj.bytesize() as usize
            } else {
                0
            },
            align: if obj.is_struct() {
                obj.minalign() as usize
            } else {
                4
            },
        },
    );
    Ok(binding)
}

pub fn resolve(bytes: &[u8]) -> Result<Model, String> {
    let model = resolve_contract(bytes)?;
    if model.services.is_empty() {
        return Err("missing rpc_service".into());
    }
    Ok(model)
}

pub fn resolve_contract(bytes: &[u8]) -> Result<Model, String> {
    if bytes.len() < 8 || !reflection::schema_buffer_has_identifier(bytes) {
        return Err("expected a BFBS file from flatc -b --schema".into());
    }
    let schema = reflection::root_as_schema(bytes).map_err(|e| e.to_string())?;
    let mut declarations: Vec<_> = schema.services().into_iter().flatten().collect();
    declarations.sort_by_key(|s| s.name());
    let mut services = Vec::new();
    let mut inputs = BTreeMap::new();
    let mut outputs = BTreeMap::new();
    let mut imports = BTreeMap::new();
    let mut names = BTreeMap::new();
    let mut clients = BTreeMap::new();
    for service in declarations {
        let full = service.name();
        if let Some(attr) = service.attributes().and_then(|a| a.iter().next()) {
            return Err(format!("{full}: unsupported RPC attribute {}", attr.key()));
        }
        let name = full.rsplit('.').next().unwrap();
        let constructor_stem = name.to_case(Case::Snake);
        let client = service_stem(name).to_case(Case::Camel);
        if !full.split('.').all(ident)
            || !rust_ident(name)
            || !ident(&client)
            || matches!(name, "RpcError" | "Result" | "Vec" | "String")
            || client == "safe"
        {
            return Err(format!("invalid or reserved service name: {full}"));
        }
        if let Some(other) = clients.insert(client.clone(), full) {
            return Err(format!(
                "duplicate client namespace {client}: {other} and {full}"
            ));
        }
        if let Some(other) = names.insert(constructor_stem.clone(), full) {
            return Err(format!("duplicate generated service: {other} and {full}"));
        }
        let mut calls: Vec<_> = service
            .calls()
            .filter(|c| !c.is_empty())
            .ok_or_else(|| format!("empty service: {full}"))?
            .iter()
            .collect();
        calls.sort_by_key(|c| c.name());
        let mut methods = Vec::new();
        let mut rust_names = BTreeMap::new();
        let mut ts_names = BTreeMap::new();
        for call in calls {
            let route = format!("{full}.{}", call.name());
            if route.len() > 255 {
                return Err(format!("route exceeds 255 bytes: {route}"));
            }
            if let Some(attr) = call.attributes().and_then(|a| a.iter().next()) {
                return Err(format!("{route}: unsupported RPC attribute {}", attr.key()));
            }
            if call.request().is_struct() || call.response().is_struct() {
                return Err(format!("{route} expects table request and response types"));
            }
            let rust = call.name().to_case(Case::Snake);
            let ts = call.name().to_case(Case::Camel);
            if !ident(call.name()) || !rust_ident(&rust) || !ident(&ts) || ts == "then" {
                return Err(format!("invalid or reserved generated method: {route}"));
            }
            for (names, generated) in [(&mut rust_names, &rust), (&mut ts_names, &ts)] {
                if let Some(other) = names.insert(generated.clone(), route.clone()) {
                    return Err(format!(
                        "duplicate generated method {generated}: {other} and {route}"
                    ));
                }
            }
            methods.push(Method {
                request: payload(call.request(), schema, &route, &mut imports, &mut inputs)?,
                response: payload(call.response(), schema, &route, &mut imports, &mut outputs)?,
                route,
                rust,
                ts,
            });
        }
        services.push(Service {
            qualified_name: full.into(),
            name: name.into(),
            constructor_stem,
            client,
            methods,
        });
    }
    // flatc also emits declarations that no RPC references.
    for object in schema.objects() {
        for field in object.fields() {
            if field.type_().base_type() == reflection::BaseType::Array {
                return Err(format!(
                    "{}.{}: unsupported fixed array",
                    object.name(),
                    field.name()
                ));
            }
        }
    }
    let source_files = schema
        .fbs_files()
        .into_iter()
        .flat_map(|files| files.iter())
        .filter_map(|file| file.filename().strip_prefix("//").map(str::to_owned))
        .collect();
    Ok(Model {
        source_files,
        services,
        imports,
        inputs,
        outputs,
    })
}
