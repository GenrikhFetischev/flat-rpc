# Use flatc as the single schema compiler

Maintaining a separate grammar and two generators risks interpreting the same schema differently across targets. Compile source schemas with flatc and share one BFBS-based service model between CLI and Cargo builds. Retire the handwritten path once the replacement passes the [migration checks](../specs/06-distribution.md#legacy-retirement).
