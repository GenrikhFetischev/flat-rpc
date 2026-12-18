#[allow(unused_imports, dead_code, mismatched_lifetime_syntaxes)]
pub mod schema {
    include!("bindings/schema_generated.rs");
}
#[allow(dead_code)]
mod rpc {
    include!("bindings/rpc.rs");
}

use rpc::*;

use schema::demo::MessageT;
