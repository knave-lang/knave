use std::rc::Rc;

use super::borrow_holding_types::BorrowHoldingTypes;
use super::value_detail::ValueDetail;
use crate::ownership::loan_slots::{
    AddedReference, FieldReads, HiddenReferences, PartMoves, PartSource, SlotLinks, TracedPart,
};
use crate::ownership::result_ties::ResultTies;
use crate::types::{ExtraLayers, Type, TypedArgument, TypedExpr};

pub struct DividedValues<'p> {
    fields: FieldReads<'p>,
    ties: Rc<ResultTies<'p>>,
}

impl<'p> DividedValues<'p> {
    pub fn new(ties: Rc<ResultTies<'p>>) -> Self {
        Self {
            fields: FieldReads::new(ties.program()),
            ties,
        }
    }
}

impl PartSource for DividedValues<'_> {
    fn moves_of(&self, part: TracedPart<'_>) -> Rc<PartMoves> {
        self.fields.moves_of(part)
    }
}

impl ValueDetail for DividedValues<'_> {
    fn fields(&self) -> &FieldReads<'_> {
        &self.fields
    }

    fn added_reference(&self, read: &TypedExpr) -> AddedReference {
        self.fields.added_reference(read)
    }

    fn layers_followed(&self, coerced_away: usize) -> usize {
        coerced_away
    }

    fn layers_taken_off(&self, argument: &TypedArgument, parameter: Option<&Type>) -> usize {
        ExtraLayers::of(argument, parameter).count()
    }

    fn onto_the_shown_type(&self, hidden_references: usize) -> SlotLinks {
        HiddenReferences::new(hidden_references).links_out()
    }

    fn follows_a_copy(&self, copied: &Type, holding: &BorrowHoldingTypes<'_>) -> bool {
        holding.include(copied)
    }

    fn outlived_by_references(&self, ty: &Type) -> SlotLinks {
        self.fields.parts().slots().outlived_by_references(ty)
    }

    fn call_links(&self, callee: &TypedExpr, position: usize) -> Rc<SlotLinks> {
        self.ties.links(callee, position)
    }

    fn ties_through_functions(&self) -> Option<&ResultTies<'_>> {
        Some(&self.ties)
    }
}
