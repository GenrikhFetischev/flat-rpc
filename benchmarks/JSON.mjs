const writer = new TextEncoder(),
  reader = new TextDecoder();
export const encode = (value) => writer.encode(JSON.stringify(value));
export const decode = (bytes) => JSON.parse(reader.decode(bytes));
