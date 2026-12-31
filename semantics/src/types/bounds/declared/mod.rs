mod admissible;
mod admissible_types;
mod bound_only_problems;
mod bound_origin_problems;
mod declared_generic_bounds;
mod generic_bound_check;
#[cfg(test)]
mod generic_bound_fixture;
mod generic_bound_tables;

pub(in crate::types) use admissible::Admissible;
pub(in crate::types) use admissible_types::AdmissibleTypes;
pub(in crate::types) use bound_only_problems::{BoundOnlyProblems, NamedUnheld};
pub(in crate::types) use bound_origin_problems::BoundOriginProblems;
pub(in crate::types) use declared_generic_bounds::DeclaredGenericBounds;
pub(in crate::types) use generic_bound_check::GenericBoundCheck;
#[cfg(test)]
pub(super) use generic_bound_fixture::GenericBoundFixture;
pub(in crate::types) use generic_bound_tables::GenericBoundTables;
