use std::rc::Rc;

use super::borrow_holding_types::BorrowHoldingTypes;
use super::value_detail::ValueDetail;
use crate::ownership::loan_slots::{
    AddedReference, FieldReads, PartMoves, PartSource, SlotLinks, SlotMove, TracedPart,
};
use crate::ownership::result_ties::ResultTies;
use crate::types::{Type, TypedArgument, TypedExpr};

pub struct WholeValues<'p> {
    fields: FieldReads<'p>,
    ties: Rc<ResultTies<'p>>,
}

impl<'p> WholeValues<'p> {
    pub fn new(ties: Rc<ResultTies<'p>>) -> Self {
        Self {
            fields: FieldReads::new(ties.program()),
            ties,
        }
    }
}

impl PartSource for WholeValues<'_> {
    fn moves_of(&self, _part: TracedPart<'_>) -> Rc<PartMoves> {
        Rc::new(PartMoves::in_place())
    }
}

impl ValueDetail for WholeValues<'_> {
    fn fields(&self) -> &FieldReads<'_> {
        &self.fields
    }

    fn added_reference(&self, read: &TypedExpr) -> AddedReference {
        match self.fields.added_reference(read) {
            AddedReference::ToACopy => AddedReference::None,
            added => added,
        }
    }

    fn layers_followed(&self, _coerced_away: usize) -> usize {
        0
    }

    fn layers_taken_off(&self, argument: &TypedArgument, _parameter: Option<&Type>) -> usize {
        (argument.layers_collapsed_onto_a_shared_reference()).unwrap_or_default()
    }

    fn follows_a_copy(&self, _copied: &Type, _holding: &BorrowHoldingTypes<'_>) -> bool {
        false
    }

    fn outlived_by_references(&self, _ty: &Type) -> SlotLinks {
        SlotMove::STAY.into()
    }

    fn call_links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        self.ties.links_to_a_part(callee, position)
    }

    fn ties_through_functions(&self) -> Option<&ResultTies<'_>> {
        None
    }
}
