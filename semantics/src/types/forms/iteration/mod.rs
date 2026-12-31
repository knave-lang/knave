mod collection_iteration;
mod collection_iteration_typing;
mod copied_items;
mod iterated_argument;
mod iterated_argument_typing;
#[cfg(test)]
mod iteration_fixture;
mod map_iteration;
mod map_iteration_typing;
mod slice_iteration;
mod slice_iteration_typing;

pub(in crate::types) use collection_iteration::CollectionIteration;
pub(super) use collection_iteration_typing::CollectionIterationTyping;
pub(super) use copied_items::CopiedItems;
pub(super) use iterated_argument_typing::IteratedArgumentTyping;
#[cfg(test)]
use iteration_fixture::{IterationCall, IterationFixture};
pub(in crate::types) use map_iteration::MapIteration;
pub(super) use map_iteration_typing::MapIterationTyping;
pub(super) use slice_iteration::SliceIteration;
pub(super) use slice_iteration_typing::SliceIterationTyping;
