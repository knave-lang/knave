mod function_place;
mod hidden_borrows;
mod lifetime_names;
mod lifetime_scope;
mod outer_reference;
mod result_borrow;
mod type_place;
mod type_position;

pub(in crate::emit) use function_place::FunctionPlace;
pub(in crate::emit) use hidden_borrows::HiddenBorrows;
pub(in crate::emit) use lifetime_names::LifetimeNames;
pub(in crate::emit) use lifetime_scope::LifetimeScope;
pub(in crate::emit) use outer_reference::OuterReference;
pub(in crate::emit) use result_borrow::ResultBorrow;
pub(in crate::emit) use type_place::TypePlace;
pub(in crate::emit) use type_position::TypePosition;
