export type Sample = { label: string; child: {label: string} | null; values: number[] };
const encoder = new TextEncoder();
const decoder = new TextDecoder();
export const encode = (value: Sample) => encoder.encode(JSON.stringify(value));
export const decode = (bytes: Uint8Array): Sample => JSON.parse(decoder.decode(bytes));
