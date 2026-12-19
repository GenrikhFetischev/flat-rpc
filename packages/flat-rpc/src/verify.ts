import { RpcError } from "./client.js";

// Generated descriptors refer to records by index so recursive schemas stay finite.
type Kind =
  | { kind: "scalar"; width: number; bytes?: boolean }
  | { kind: "bool" | "string" }
  | { kind: "enum"; width: number; signed: boolean; values: ReadonlySet<number> }
  | { kind: "object"; index: number }
  | { kind: "union"; cases: readonly (readonly [number, number])[] };

type Field = Kind & { slot: number; required: boolean; vector: boolean };
export type Layout = readonly { size: number; align: number; fields: readonly Field[] }[];

const decoder = new TextDecoder("utf-8", { fatal: true });

function check(valid: boolean): asserts valid {
  if (!valid) throw new RangeError();
}

// One traversal per occurrence, including repeated references. The reader will
// materialize each occurrence separately, so memoizing would undercount work.
function verify(bytes: Uint8Array, layout: Layout, root: number) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const u32 = (at: number) => view.getUint32(at, true);
  const u16 = (at: number) => view.getUint16(at, true);
  let budget = 8 << 20;
  let records = 65536;
  let fields = 1 << 20;
  let elements = 262144;

  function span(at: number, size: number, align: number) {
    check(at >= 0 && at % align === 0 && at + size <= bytes.length);
    budget -= size;
    check(budget >= 0);
  }

  function pointer(at: number) {
    const delta = u32(at);
    check(delta >= 4 && delta <= 0x7fffffff && delta % 4 === 0);
    check(at + delta + 4 <= bytes.length);
    return at + delta;
  }

  function width(type: Kind) {
    switch (type.kind) {
      case "bool": return 1;
      case "enum": case "scalar": return type.width;
      case "object": return layout[type.index].size || 4;
      default: return 4;
    }
  }

  function alignment(type: Kind) {
    return type.kind === "object" ? layout[type.index].align : width(type);
  }

  function item(type: Kind, at: number, depth: number) {
    switch (type.kind) {
      case "bool": check(bytes[at] <= 1); break;
      case "enum": {
        const n = type.width === 1 ? (type.signed ? view.getInt8(at) : bytes[at])
          : type.width === 2 ? (type.signed ? view.getInt16(at, true) : u16(at))
          : type.signed ? view.getInt32(at, true) : u32(at);
        check(type.values.has(n));
        break;
      }
      case "object":
        record(type.index, layout[type.index].size ? at : pointer(at), depth + 1);
        break;
      case "string": {
        const target = pointer(at);
        const length = u32(target);
        const start = target + 4;
        span(start, length + 1, 1);
        check(bytes[start + length] === 0);
        decoder.decode(bytes.subarray(start, start + length));
        break;
      }
    }
  }

  function record(index: number, base: number, depth: number) {
    check(depth <= 64 && --records >= 0);
    const schema = layout[index];
    const inline = schema.size !== 0;
    let size = schema.size;
    let vt = 0, len = 0;
    check(base >= 4 && base % schema.align === 0);
    if (!inline) {
      vt = base - view.getInt32(base, true);
      check(vt >= 4 && vt + 4 <= bytes.length);
      len = u16(vt);
      size = u16(vt + 2);
      // The pinned TS runtime uses signed 16-bit reads for vtable slots.
      check(len >= 4 && size >= 4 && len % 2 === 0 && len <= 0x7fff && size <= 0x7fff);
      span(vt, len, 2);
      check(vt + len <= base || base + size <= vt);
    }
    span(base, size, schema.align);
    const slot = (key: number) => key < len ? u16(vt + key) : 0;
    fields -= schema.fields.length;
    check(fields >= 0);
    for (const field of schema.fields) {
      const offset = inline ? field.slot : slot(field.slot);
      const at = base + offset;
      if (field.kind === "union") {
        const tag = slot(field.slot - 2);
        if (!tag && !offset && !field.required) continue;
        check(tag >= 4 && tag < size && offset >= 4 && offset + 4 <= size && at % 4 === 0);
        const variant = field.cases.find(([id]) => id === bytes[base + tag]);
        check(variant !== undefined);
        record(variant[1], pointer(at), depth + 1);
        continue;
      }
      if (!inline && !offset) {
        check(!field.required);
        continue;
      }
      const stride = width(field);
      const align = alignment(field);
      check((inline || offset >= 4) && offset + (field.vector ? 4 : stride) <= size);
      check(at % (field.vector ? 4 : align) === 0);
      if (!field.vector) {
        item(field, at, depth);
        continue;
      }
      const target = pointer(at);
      const count = u32(target);
      span(target + 4, count * stride, align);
      if (field.kind === "scalar" && stride === 1 && field.bytes) continue;
      elements -= count;
      check(elements >= 0);
      if (field.kind !== "scalar") {
        for (let i = 0; i < count; i++) item(field, target + 4 + i * stride, depth);
      }
    }
  }

  check(bytes.length >= 4);
  record(root, pointer(0), 1);
}

export function verifyRequest(bytes: Uint8Array, layout: Layout, root: number): Uint8Array {
  // Keep the checked view stable even for shared memory or unaligned adapters.
  const body = bytes.byteOffset % 8 || !(bytes.buffer instanceof ArrayBuffer)
    ? new Uint8Array(bytes) : bytes;
  verify(body, layout, root);
  return body;
}

export function verifyResponse(bytes: Uint8Array, layout: Layout, root: number): Uint8Array {
  try {
    return verifyRequest(bytes, layout, root);
  } catch {
    throw new RpcError("InvalidResponse", true);
  }
}
