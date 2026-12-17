# Use standard FlatBuffers service declarations

The prototype required application schemas to repeat their message types in a routing union, which made methods sharing a request type ambiguous. For the preview, use ordinary FlatBuffers service declarations without flat-rpc attributes, custom syntax or an application-owned routing envelope. Keep transport policy outside the schema so existing FlatBuffers tools can consume the same contract.
