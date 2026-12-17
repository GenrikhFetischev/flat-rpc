# Expose plain TypeScript contracts

Generated FlatBuffers classes expose serialization methods and multiple representations of text to application code. Generate plain interfaces and convert at the adapter boundary, accepting extra conversion work to preserve a stable application API as the serializer evolves. Both throwing and explicit-result clients share these conversions.
