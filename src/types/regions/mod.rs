mod method_lifetimes;
#[allow(clippy::module_inception)]
mod regions;
mod trait_method_lifetimes;

pub use method_lifetimes::MethodLifetimes;
pub use regions::Regions;
pub use trait_method_lifetimes::TraitMethodLifetimes;
