import { Builder, ByteBuffer } from "flatbuffers";
import { ChildT, Sample, SampleT } from "../generated/bench/bench.js";
import type { Sample as Input } from "./json.js";

export function encode({ label, child, values }: Input) {
  const b = new Builder();
  b.finish(new SampleT(label, child && new ChildT(child.label), values).pack(b));
  return b.asUint8Array();
}

export function decode(bytes: Uint8Array) {
  return Sample.getRootAsSample(new ByteBuffer(bytes)).unpack();
}
