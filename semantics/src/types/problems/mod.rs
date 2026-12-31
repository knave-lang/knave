mod assumed_collection_problems;
mod borrowed_struct;
mod bounded_owner_problems;
mod clause_problems;
mod index_problems;
mod inferred_bound_problems;
mod lent_view_problems;
mod literal_default_problems;
mod open_item_problems;
mod path_problems;
mod private_field_problems;
#[allow(clippy::module_inception)]
mod problems;
mod result_literal_default_problems;

pub(super) use assumed_collection_problems::AssumedCollectionProblems;
pub(super) use borrowed_struct::BorrowedStruct;
pub(super) use bounded_owner_problems::BoundedOwnerProblems;
pub(super) use clause_problems::ClauseProblems;
pub(super) use index_problems::IndexProblems;
pub(super) use inferred_bound_problems::InferredBoundProblems;
pub(super) use lent_view_problems::LentViewProblems;
pub(super) use literal_default_problems::LiteralDefaultProblems;
pub(super) use open_item_problems::OpenItemProblems;
pub(super) use path_problems::PathProblems;
pub(super) use private_field_problems::PrivateFieldProblems;
pub(super) use problems::{MismatchContext, ProjectionNames, TypeProblems};
pub(super) use result_literal_default_problems::ResultLiteralDefaultProblems;
