use std::rc::Rc;

use super::borrow_holding_types::BorrowHoldingTypes;
use crate::ownership::loan_slots::{AddedReference, FieldReads, PartSource, SlotLinks};
use crate::ownership::result_ties::ResultTies;
use crate::types::{Type, TypedArgument, TypedExpr};

pub trait ValueDetail: PartSource {
    fn fields(&self) -> &FieldReads<'_>;

    fn added_reference(&self, read: &TypedExpr) -> AddedReference;

    fn layers_followed(&self, coerced_away: usize) -> usize;

    fn layers_taken_off(&self, argument: &TypedArgument, parameter: Option<&Type>) -> usize;

    fn onto_the_shown_type(&self, hidden_references: usize) -> SlotLinks;

    fn follows_a_copy(&self, copied: &Type, holding: &BorrowHoldingTypes<'_>) -> bool;

    fn outlived_by_references(&self, ty: &Type) -> SlotLinks;

    fn call_links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks>;

    fn ties_through_functions(&self) -> Option<&ResultTies<'_>>;
}
