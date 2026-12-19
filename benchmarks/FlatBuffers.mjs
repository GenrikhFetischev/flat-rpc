import { Item, Child } from "./generated/schema.ts";
import { Builder, ByteBuffer } from "flatbuffers";

export function encode({ id, child, values }) {
  const b = new Builder();
  const nested = child ? Child.createChild(b, b.createString(child.name)) : 0;
  const vector = Item.createValuesVector(b, values);
  Item.startItem(b);
  Item.addId(b, id);
  Item.addChild(b, nested);
  Item.addValues(b, vector);
  b.finish(Item.endItem(b));
  return b.asUint8Array();
}

export function decode(bytes) {
  const item = Item.getRootAsItem(new ByteBuffer(bytes));
  const child = item.child();
  return {
    id: item.id(),
    ...(child && { child: { name: child.name() } }),
    values: Array.from(item.valuesArray()),
  };
}
