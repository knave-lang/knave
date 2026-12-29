use super::held_closures::HeldClosures;
use super::place_names::PlaceNames;
use super::run_forms::RunFormSearch;
use super::sure_operands::SureOperands;
use super::sure_uses::{SureUse, SureUses};
use crate::types::{Type, TypedExpr, TypedLambda, TypedProgram};

pub struct ClashSearch<'p> {
    program: &'p TypedProgram,
    operands: SureOperands<'p>,
}

impl<'p> ClashSearch<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            operands: SureOperands::new(program),
        }
    }

    pub fn operands(&self) -> &SureOperands<'p> {
        &self.operands
    }

    pub fn uses(&self) -> SureUses<'_, 'p, 'p> {
        SureUses::new(&self.operands, &self.program.bindings)
    }

    pub fn forms(&self) -> RunFormSearch<'_, 'p, 'p> {
        RunFormSearch::new(&self.operands)
    }

    pub fn held(&self) -> HeldClosures<'_, 'p> {
        HeldClosures::new(self.program, &self.operands)
    }

    pub fn names(&self) -> PlaceNames<'p> {
        PlaceNames::new(&self.program.bindings)
    }

    pub fn owned_places_lent_to(&self, closure: &'p TypedLambda) -> Vec<SureUse<'p>> {
        let mut lent = self.uses().lent_to(closure);
        lent.retain(|lent| self.is_owned(lent.value));
        lent
    }

    fn is_owned(&self, place: &TypedExpr) -> bool {
        !self.may_hold_a_borrow(&place.ty)
            && (place.field_place()).is_some_and(|place| !self.may_hold_a_borrow(place.root_type))
    }

    fn may_hold_a_borrow(&self, ty: &Type) -> bool {
        ty.holds_reference() || ty.is_held_as_view() || self.program.type_holds_borrow(ty)
    }
}
