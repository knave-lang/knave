use crate::core::{BindingId, ReferenceKind};
use crate::ownership::loans::capture_uses::{CaptureUse, CaptureUses};
use crate::ownership::loans::closure_captures::ClosureCaptures;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::types::{
    DefinitionTable, PassedCall, Type, TypedBinder, TypedExpr, TypedExprKind, TypedLambda,
    TypedLeaf, TypedProgram,
};

pub struct LentPlaces<'p> {
    program: &'p TypedProgram,
    definitions: DefinitionTable<'p>,
}

impl<'p> LentPlaces<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: DefinitionTable::of(program),
        }
    }

    pub fn called_function(&self, callee: &TypedExpr) -> Option<&'p TypedLambda> {
        let (_, function) = self.definitions.called_definition(callee)?.with_lambda()?;
        Some(function)
    }

    pub fn changed_by(&self, closure: &'p TypedLambda) -> Vec<Lending> {
        (self.lent_to(closure))
            .filter(|lent| lent.kind == ReferenceKind::Mutable)
            .map(|lent| Self::lending(&lent))
            .collect()
    }

    pub fn owned_by(&self, binders: &[&TypedBinder], closure: &'p TypedLambda) -> Vec<Lending> {
        let owned = |root: BindingId| {
            (binders.iter()).any(|binder| binder.binding == root && !self.may_borrow(&binder.ty))
        };
        (self.lent_to(closure))
            .filter(|lent| owned(lent.place.root()) && !self.may_borrow(lent.ty))
            .map(|lent| Self::lending(&lent))
            .collect()
    }

    fn lent_to(&self, closure: &'p TypedLambda) -> impl Iterator<Item = CaptureUse<'p>> {
        let lent = if closure.facts.is_move() {
            Vec::new()
        } else {
            ClosureCaptures::of(closure).uses_by_reference()
        };
        lent.into_iter().filter(|lent| !lent.ty.holds_function())
    }

    fn lending(lent: &CaptureUse<'_>) -> Lending {
        Lending::new(lent.place.clone(), <dyn LoanKind>::of(lent.kind), lent.span)
    }

    fn may_borrow(&self, ty: &Type) -> bool {
        ty.holds_reference() || ty.is_held_as_view() || self.program.type_holds_borrow(ty)
    }

    pub fn uses_in(value: &TypedExpr) -> Vec<Lending> {
        (CaptureUses::in_value(value).iter())
            .map(Self::lending)
            .collect()
    }

    pub fn returned_closure<'e>(&self, value: &'e TypedExpr) -> Option<&'e TypedLambda> {
        let call = PassedCall::of(value)?;
        let function = self.called_function(call.callee)?;
        let returned = Self::local(function.body.tail()?)?;
        let stored = &self.program.ownership.stored_function_parameters;
        let position = (function.params.iter()).position(|parameter| {
            parameter.binding == returned
                && matches!(parameter.ty, Type::Function(..))
                && !stored.contains(&returned)
        })?;
        call.arguments[position].value.lambda_value()
    }

    fn local(value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(*binding),
            _ => None,
        }
    }
}
