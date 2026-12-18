use crate::Failure;
pub use flat_rpc_core::verify::*;

pub fn request(data: &[u8], layout: &'static [Record], root: usize) -> Result<(), Failure> {
    valid(data, layout, root)
        .then_some(())
        .ok_or(Failure::InvalidRequest)
}
