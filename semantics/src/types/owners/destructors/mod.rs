mod destructor_check;
mod destructor_problems;
mod destructor_site;
#[allow(clippy::module_inception)]
mod destructors;
mod trait_needed_by_body;

pub(in crate::types) use destructor_check::DestructorCheck;
pub(in crate::types) use destructor_problems::DestructorProblems;
pub use destructors::Destructors;
