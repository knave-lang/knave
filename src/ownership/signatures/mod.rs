mod inline_signature;
mod method_elisions;
mod method_signature;
mod opaque_borrows;
mod shared_lifetimes;
mod signature_borrows;

pub use inline_signature::InlineSignature;
pub use method_elisions::{MethodElisions, MethodLifetimes, TraitMethodElisions};
pub use method_signature::MethodSignature;
pub use opaque_borrows::OpaqueBorrows;
pub use shared_lifetimes::SharedLifetimes;
