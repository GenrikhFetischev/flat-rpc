use super::model::{Field, Model};
use flatbuffers_reflection::reflection::BaseType;
use std::fmt::Write;

pub fn generate(model: &Model) -> String {
    let mut out = String::new();
    for (path, alias) in &model.imports {
        writeln!(out, r#"import * as fb{alias} from "./{path}.js";"#).unwrap();
    }
    out.push_str(include_str!("client.ts.txt"));
    for (table, fields) in &model.inputs {
        input(&mut out, table, fields);
    }
    for (table, fields) in &model.outputs {
        output(&mut out, table, fields);
    }
    let mut setup = String::new();
    let mut clients = String::new();
    let mut safe = String::new();
    for (i, service) in model.services.iter().enumerate() {
        let name = &service.name;
        let key = &service.client;
        writeln!(setup, "  const service{i} = create{name}Client(invoke);").unwrap();
        writeln!(clients, "    {key}: service{i},").unwrap();
        writeln!(safe, "      {key}: {{").unwrap();
        writeln!(out, "export function create{name}Client(call: Unary, interceptors: readonly Interceptor[] = []) {{\n  const invoke = intercept(call, interceptors);\n  return {{").unwrap();
        for method in &service.methods {
            let route = &method.route;
            let key = &method.ts;
            let req = method.request.ts.replace('.', "_");
            let res = &method.response.ts;
            let table = &method.response.name;
            let response = res.replace('.', "_");
            writeln!(safe, "        {key}: safe(service{i}.{key}),").unwrap();
            writeln!(out, r#"    async {key}(request: Input_{req}, options?: CallOptions): Promise<Output_{response}> {{
      const builder = new Builder();
      builder.finish(build_{req}(builder, request));
      const bytes = await invoke("{route}", builder.asUint8Array(), options);
      const response = {res}.getRootAs{table}(new ByteBuffer(bytes));
      return read_{response}(response);
    }},"#).unwrap();
        }
        safe.push_str("      },\n");
        out.push_str("  };\n}\n\n");
    }
    writeln!(out, "export function createClient(call: Unary, interceptors: readonly Interceptor[] = []) {{\n  const invoke = intercept(call, interceptors);\n{setup}  return {{\n{clients}    safe: {{\n{safe}    }},\n  }};\n}}").unwrap();
    out
}

impl Field {
    fn is_bytes(&self) -> bool {
        self.vector && self.kind == BaseType::UByte
    }

    fn public_type(&self, table: &str, prefix: &str) -> String {
        let nullable = if self.required { "" } else { " | null" };
        if self.is_bytes() {
            return format!("Uint8Array{nullable}");
        }
        if let Some(target) = &self.nested {
            let id = target.replace('.', "_");
            let suffix = if self.vector { "[]" } else { nullable };
            return format!("{prefix}_{id}{suffix}");
        }
        let ty = format!("Plain<{table}T[\"{}\"]>", self.name);
        if self.required {
            format!("NonNullable<{ty}>")
        } else {
            ty
        }
    }

    fn offset(&self, table: &str, suffix: &str) -> Option<String> {
        let value = format!("value.{}", self.name);
        if self.is_bytes() {
            return Some(format!("builder.createByteVector({value})"));
        }
        let build = self
            .nested
            .as_ref()
            .map(|name| format!("build_{}", name.replace('.', "_")));
        if self.vector {
            let values = if let Some(build) = build {
                format!("{value}.map(item => {build}(builder, item))")
            } else if self.kind == BaseType::String {
                format!("{value}.map(item => builder.createString(item))")
            } else {
                value
            };
            return Some(format!("{table}.create{suffix}Vector(builder, {values})"));
        }
        if self.kind == BaseType::String {
            return Some(format!("builder.createString({value})"));
        }
        build.map(|build| format!("{build}(builder, {value})"))
    }

    fn read(&self) -> String {
        let name = &self.name;
        if self.is_bytes() {
            return if self.required {
                format!("value.{name}Array().slice()")
            } else {
                format!("value.{name}Array()?.slice() ?? null")
            };
        }
        let convert = self
            .nested
            .as_ref()
            .map(|name| format!("read_{}", name.replace('.', "_")));
        if self.vector {
            let item = format!("value.{name}(i)!");
            let read = convert.map(|f| format!("{f}({item})")).unwrap_or(item);
            return format!("Array.from({{ length: value.{name}Length() }}, (_, i) => {read})");
        }
        if let Some(read) = convert {
            return if self.required {
                format!("{read}(value.{name}())")
            } else {
                format!("value.{name}() === null ? null : {read}(value.{name}()!)")
            };
        }
        format!("value.{name}()")
    }
}

// Use flatc's table methods to keep absent byte vectors distinct from empty ones.
// All child offsets must be complete before starting the containing table.
fn input(out: &mut String, table: &str, fields: &[Field]) {
    let id = table.replace('.', "_");
    let class = table.rsplit('.').next().unwrap();
    writeln!(out, "interface Input_{id} {{").unwrap();
    let mut prepare = String::new();
    let mut add = String::new();
    for field in fields {
        let name = &field.name;
        let optional = if field.required { "" } else { "?" };
        let ty = field.public_type(table, "Input");
        writeln!(out, "  {name}{optional}: {ty};").unwrap();
        if field.required {
            writeln!(
                prepare,
                "  if (value.{name} == null) throw new TypeError(\"{name} is required\");"
            )
            .unwrap();
        }
        let mut checks = String::new();
        validate(&mut checks, field);
        if !checks.is_empty() {
            writeln!(
                prepare,
                "  if (value.{name} !== undefined) {{\n{checks}  }}"
            )
            .unwrap();
        }
        let mut suffix = name.clone();
        suffix[..1].make_ascii_uppercase();
        let arg = if let Some(expression) = field.offset(table, &suffix) {
            writeln!(
                prepare,
                "  const offset_{name} = value.{name} == null ? 0 : {expression};"
            )
            .unwrap();
            format!("offset_{name}")
        } else {
            format!("value.{name}")
        };
        writeln!(
            add,
            "  if (value.{name} != null) {table}.add{suffix}(builder, {arg});"
        )
        .unwrap();
    }
    writeln!(out, "}}\nfunction build_{id}(builder: Builder, value: Input_{id}): number {{\n{prepare}  {table}.start{class}(builder);\n{add}  return {table}.end{class}(builder);\n}}\n").unwrap();
}

fn output(out: &mut String, table: &str, fields: &[Field]) {
    let id = table.replace('.', "_");
    writeln!(out, "interface Output_{id} {{").unwrap();
    let mut assignments = String::new();
    for field in fields {
        let name = &field.name;
        let ty = field.public_type(table, "Output");
        writeln!(out, "  {name}: {ty};").unwrap();
        writeln!(assignments, "    {name}: {},", field.read()).unwrap();
    }
    writeln!(out, "}}\nfunction read_{id}(value: {table}): Output_{id} {{\n  return {{\n{assignments}  }};\n}}\n").unwrap();
}

// Validate before flatc's builder can coerce or truncate a JavaScript value.
fn validate(out: &mut String, field: &Field) {
    let name = &field.name;
    let v = format!("value.{name}");
    if field.vector {
        if field.is_bytes() {
            writeln!(out, "    if ({v} !== null && !({v} instanceof Uint8Array)) throw new TypeError(\"{name} must be Uint8Array\");").unwrap();
        }
        return;
    }
    let kind = field.kind;
    let nullable = field.optional || (kind == BaseType::String && !field.required);
    let guard = if nullable {
        format!("{v} !== null && ")
    } else {
        String::new()
    };
    let (ty, range) = match kind {
        BaseType::String => ("string", None),
        BaseType::Bool => ("boolean", None),
        BaseType::Long => (
            "bigint",
            Some(format!(
                "{v} < -9223372036854775808n || {v} > 9223372036854775807n"
            )),
        ),
        BaseType::ULong => (
            "bigint",
            Some(format!("{v} < 0n || {v} > 18446744073709551615n")),
        ),
        BaseType::Float => (
            "number",
            Some(format!("!Number.isFinite(Math.fround({v}))")),
        ),
        BaseType::Double => ("number", Some(format!("!Number.isFinite({v})"))),
        _ => {
            let (min, max): (i64, i64) = match kind {
                BaseType::Byte => (-128, 127),
                BaseType::UByte => (0, 255),
                BaseType::Short => (-32768, 32767),
                BaseType::UShort => (0, 65535),
                BaseType::Int => (-2147483648, 2147483647),
                BaseType::UInt => (0, 4294967295),
                _ => return,
            };
            (
                "number",
                Some(format!(
                    "!Number.isInteger({v}) || {v} < {min} || {v} > {max}"
                )),
            )
        }
    };
    writeln!(
        out,
        "    if ({guard}typeof {v} !== \"{ty}\") throw new TypeError(\"{name} must be {ty}\");"
    )
    .unwrap();
    if let Some(condition) = range {
        writeln!(
            out,
            "    if ({guard}({condition})) throw new RangeError(\"{name} out of range\");"
        )
        .unwrap();
    }
}
