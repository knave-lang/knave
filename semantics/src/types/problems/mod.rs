mod borrowed_struct;
mod path_problems;
#[allow(clippy::module_inception)]
mod problems;

pub(super) use borrowed_struct::BorrowedStruct;
pub(super) use path_problems::PathProblems;
pub(super) use problems::{MismatchContext, ProjectionNames, TypeProblems};
