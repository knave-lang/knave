mod implemented_methods;
mod method_elisions;
mod method_signature;
mod opaque_borrows;
mod shared_lifetimes;
mod shared_parameters;
mod signature_borrows;

pub use implemented_methods::ImplementedMethods;
pub use method_elisions::MethodElisions;
pub use method_signature::MethodSignature;
pub use opaque_borrows::OpaqueBorrows;
pub use shared_lifetimes::SharedLifetimes;
pub use shared_parameters::SharedParameters;
