#[allow(unused_imports, dead_code, mismatched_lifetime_syntaxes)]
pub mod schema {
    include!("bindings/schema_generated.rs");
}
include!("bindings/rpc.rs");

use schema::demo::MessageT;
