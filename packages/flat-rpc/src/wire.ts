import { verifyError } from "./error-body.js";

export type Frame = { id: number; body: Uint8Array } & (
  | { kind: "request"; route: string }
  | { kind: "success" | "error"; route?: never }
);

const defaultLimit = 1 << 20;
const bodyStart = (n: number) => 8 + Math.ceil(n / 8) * 8;

function check(ok: boolean): void {
  if (!ok) throw new RangeError("invalid frame");
}

function validate(frame: Frame): void {
  check(Number.isInteger(frame.id) && frame.id > 0 && frame.id <= 0xffffffff);
  if (frame.kind === "request") {
    check(typeof frame.route === "string" && frame.route.length <= 255 &&
      /^[A-Za-z_][A-Za-z_0-9]*(\.[A-Za-z_][A-Za-z_0-9]*)+$/.test(frame.route));
  } else {
    check(frame.route === undefined && (frame.kind === "success" || frame.kind === "error"));
    if (frame.kind === "error") verifyError(frame.body);
  }
}

export function encode(frame: Frame, limit = defaultLimit): Uint8Array<ArrayBuffer> {
  check(Number.isSafeInteger(limit) && frame.body.length <= limit);
  validate(frame);
  const route = frame.route ?? "";
  const start = bodyStart(route.length);
  check(start + frame.body.length <= limit);
  const bytes = new Uint8Array(start + frame.body.length);
  const header = new DataView(bytes.buffer);
  bytes[0] = 1;
  bytes[1] = frame.kind === "request" ? 1 : frame.kind === "success" ? 2 : 3;
  header.setUint16(2, route.length, true);
  header.setUint32(4, frame.id, true);
  bytes.set(new TextEncoder().encode(route), 8);
  bytes.set(frame.body, start);
  return bytes;
}

export function decode(bytes: Uint8Array, limit = defaultLimit): Frame {
  check(Number.isSafeInteger(limit) && bytes.length <= limit);
  check(bytes.length >= 8 && bytes[0] === 1 && bytes[1] >= 1 && bytes[1] <= 3);
  const header = new DataView(bytes.buffer, bytes.byteOffset, bytes.length);
  const n = header.getUint16(2, true);
  const id = header.getUint32(4, true);
  const start = bodyStart(n);
  check(n <= 255 && start <= bytes.length && (bytes[1] === 1 || n === 0));
  for (let i = 8 + n; i < start; i++) check(bytes[i] === 0);
  const view = bytes.subarray(start);
  // Buffer.slice() shares storage. A shifted view needs a fresh aligned allocation.
  const body = view.byteOffset % 8 ? new Uint8Array(view) : view;
  const frame: Frame = bytes[1] === 1
    ? { kind: "request", route: String.fromCharCode(...bytes.subarray(8, 8 + n)), id, body }
    : { kind: bytes[1] === 2 ? "success" : "error", id, body };
  validate(frame);
  return frame;
}

/** One per responder connection. Close the connection on any decode failure. */
export class RequestDecoder {
  #highest = 0;

  decode(bytes: Uint8Array, limit = defaultLimit) {
    const frame = decode(bytes, limit);
    if (frame.kind !== "request" || frame.id <= this.#highest) {
      throw new RangeError("invalid frame: expected increasing request ID");
    }
    this.#highest = frame.id;
    return frame;
  }
}
