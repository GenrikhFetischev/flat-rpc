// Verify the four fields of protocol/schemas/errors.fbs before any generated
// accessor runs. Future fields are opaque until a reader understands them.
const utf8 = new TextDecoder("utf-8", { fatal: true });

export function verifyError(body: Uint8Array) {
  let code = 0;
  let retryAfterMs = 0;
  let message: string | undefined;
  let details: Uint8Array | undefined;
  const view = new DataView(body.buffer, body.byteOffset, body.length);
  const check = (ok: boolean) => {
    if (!ok) throw new RangeError("invalid frame: malformed RpcError");
  };
  check(body.length >= 4);
  const table = view.getUint32(0, true);
  check(table >= 4 && table % 4 === 0 && table + 4 <= body.length);
  const vtable = table - view.getInt32(table, true);
  check(vtable >= 4 && vtable % 2 === 0 && vtable + 4 <= body.length);
  const size = view.getUint16(vtable, true);
  const objectSize = view.getUint16(vtable + 2, true);
  check(size >= 4 && size % 2 === 0 && vtable + size <= body.length);
  check(objectSize >= 4 && table + objectSize <= body.length);

  for (let index = 0; index < 4 && 4 + 2 * index < size; index++) {
    const offset = view.getUint16(vtable + 4 + 2 * index, true);
    if (!offset) continue;
    const width = index === 0 ? 2 : 4;
    check(offset >= 4 && offset % width === 0 && offset + width <= objectSize);
    if (index === 0) {
      code = view.getUint16(table + offset, true);
      continue;
    }
    if (index === 3) {
      retryAfterMs = view.getUint32(table + offset, true);
      continue;
    }

    const field = table + offset;
    const vector = field + view.getUint32(field, true);
    check(vector >= field + 4 && vector % 4 === 0 && vector + 4 <= body.length);
    const length = view.getUint32(vector, true);
    const end = vector + 4 + length;
    check(length <= (index === 1 ? 4096 : 65536) && end <= body.length);
    if (index === 1) {
      check(body[end] === 0);
      try {
        message = utf8.decode(body.subarray(vector + 4, end));
      } catch {
        throw new RangeError("invalid frame: malformed UTF-8");
      }
    } else {
      details = body.subarray(vector + 4, end);
    }
  }
  return { code, message, details, retryAfterMs };
}
