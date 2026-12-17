use super::model::Model;
use std::fmt::Write;

pub fn generate(model: &Model) -> String {
    let mut out = String::new();
    for (path, alias) in &model.imports {
        writeln!(out, r#"import * as fb{alias} from "./{path}.js";"#).unwrap();
    }
    out.push_str(include_str!("client.ts.txt"));
    for (table, fields) in &model.inputs {
        let id = table.replace('.', "_");
        writeln!(out, "interface Input_{id} {{").unwrap();
        let mut assignments = String::new();
        for field in fields {
            let name = &field.name;
            let optional = if field.required { "" } else { "?" };
            let (ty, value) = if let Some(target) = &field.nested {
                let target = target.replace('.', "_");
                if field.vector {
                    (
                        format!("Input_{target}[]"),
                        format!("value.{name}.map(build_{target})"),
                    )
                } else if field.required {
                    (
                        format!("Input_{target}"),
                        format!("build_{target}(value.{name})"),
                    )
                } else {
                    (
                        format!("Input_{target} | null"),
                        format!("value.{name} === null ? null : build_{target}(value.{name})"),
                    )
                }
            } else {
                let ty = format!("Plain<{table}T[\"{name}\"]>");
                let ty = if field.required {
                    format!("NonNullable<{ty}>")
                } else {
                    ty
                };
                (ty, format!("value.{name}"))
            };
            writeln!(out, "  {name}{optional}: {ty};").unwrap();
            writeln!(
                assignments,
                "  if (value.{name} !== undefined) result.{name} = {value};"
            )
            .unwrap();
        }
        writeln!(out, "}}\nfunction build_{id}(value: Input_{id}): {table}T {{\n  const result = new {table}T();\n{assignments}  return result;\n}}\n").unwrap();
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
            writeln!(safe, "        {key}: safe(service{i}.{key}),").unwrap();
            writeln!(out, r#"    async {key}(request: Input_{req}, options?: CallOptions): Promise<Plain<{res}T>> {{
      const builder = new Builder();
      const input = build_{req}(request);
      builder.finish(input.pack(builder));
      const bytes = await invoke("{route}", builder.asUint8Array(), options);
      const response = {res}.getRootAs{table}(new ByteBuffer(bytes)).unpack();
      return structuredClone(response) as Plain<{res}T>;
    }},"#).unwrap();
        }
        safe.push_str("      },\n");
        out.push_str("  };\n}\n\n");
    }
    writeln!(out, "export function createClient(call: Unary, interceptors: readonly Interceptor[] = []) {{\n  const invoke = intercept(call, interceptors);\n{setup}  return {{\n{clients}    safe: {{\n{safe}    }},\n  }};\n}}").unwrap();
    out
}
