# Encode errors as a framework-owned FlatBuffers table

A code followed by raw text is compact but hard to extend with structured details or retry guidance. Use a shared RpcError table so error metadata can evolve independently of application schemas.
