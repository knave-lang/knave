mod hidden_results;
mod method_elisions;
mod method_lifetimes;
mod method_signature;
mod opaque_borrows;
mod result_positions;
mod shared_lifetimes;
mod shared_parameters;
mod signature_borrows;

pub use hidden_results::HiddenResults;
pub use method_elisions::{MethodElisions, TraitMethodElisions};
pub use method_lifetimes::MethodLifetimes;
pub use method_signature::MethodSignature;
pub use opaque_borrows::OpaqueBorrows;
pub use result_positions::ResultPositions;
pub use shared_lifetimes::SharedLifetimes;
pub use shared_parameters::SharedParameters;
