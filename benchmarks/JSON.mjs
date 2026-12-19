const writer = new TextEncoder(),
  reader = new TextDecoder();
/** @typedef {import("./generated/rpc-contracts.js").Input_fb0_Item} Item */
/** @param {Item} value */
export const encode = (value) => writer.encode(JSON.stringify(value));
/**
 * @param {Uint8Array} bytes
 * @returns {Item}
 */
export const decode = (bytes) => JSON.parse(reader.decode(bytes));
