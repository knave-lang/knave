mod assumed_collection_problems;
mod bounded_owner_problems;
mod clause_problems;
mod destructor_problems;
mod index_problems;
mod inferred_bound_problems;
mod lifetime_problems;
mod literal_default_problems;
mod mut_borrow_problems;
mod open_item_problems;
#[allow(clippy::module_inception)]
mod problems;
mod result_literal_default_problems;

pub(super) use assumed_collection_problems::AssumedCollectionProblems;
pub(super) use bounded_owner_problems::BoundedOwnerProblems;
pub(super) use clause_problems::ClauseProblems;
pub(super) use destructor_problems::{DestructorProblems, DestructorSite, TraitNeededByBody};
pub(super) use index_problems::IndexProblems;
pub(super) use inferred_bound_problems::InferredBoundProblems;
pub(super) use lifetime_problems::LifetimeProblems;
pub(super) use literal_default_problems::LiteralDefaultProblems;
pub(super) use mut_borrow_problems::MutBorrowProblems;
pub(super) use open_item_problems::OpenItemProblems;
pub(super) use problems::{MismatchContext, ProjectionNames, TypeProblems};
pub(super) use result_literal_default_problems::ResultLiteralDefaultProblems;
