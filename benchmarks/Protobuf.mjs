import protobuf from "protobufjs/light.js";
const child = new protobuf.Type("Child").add(
  new protobuf.Field("name", 1, "string"),
);
const item = new protobuf.Type("Item")
  .add(new protobuf.Field("id", 1, "uint32"))
  .add(new protobuf.Field("child", 2, "Child"))
  .add(new protobuf.Field("values", 3, "uint32", "repeated"));
new protobuf.Root().add(child).add(item);
export const encode = (value) => item.encode(value).finish();
export const decode = (bytes) =>
  item.toObject(item.decode(bytes), { arrays: true });
