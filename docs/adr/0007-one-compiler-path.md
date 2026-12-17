# Use flatc as the single schema compiler

Maintaining a separate grammar and two generators risks interpreting the same schema differently across targets. Compile source schemas with flatc and share one BFBS-based service model between CLI and Cargo builds. The [migration checks](../specs/06-distribution.md#legacy-retirement) cover retirement of the handwritten path. See the [migration guide and recovery revision](../../README.md#migrate-from-the-handwritten-compiler).
