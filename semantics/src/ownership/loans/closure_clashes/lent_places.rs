use crate::core::{BindingId, ReferenceKind, TextOrigin};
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

    pub fn changed_by_the_prelude(&self, callee: &TypedExpr, position: usize) -> bool {
        let is_of_the_prelude = (self.definitions.called_template(callee))
            .is_some_and(|template| template.origin == TextOrigin::Embedded);
        is_of_the_prelude
            && matches!(
                self.declared_parameter(callee, position),
                Some(Type::Mut(..))
            )
    }

    fn declared_parameter<'t>(
        &'t self,
        callee: &'t TypedExpr,
        position: usize,
    ) -> Option<&'t Type> {
        let definition = self.definitions.called_definition(callee);
        let declared = definition.map_or(&callee.ty, |definition| &definition.scheme.body);
        declared.parameters()?.get(position)
    }

    pub fn owned_by(&self, binders: &[&TypedBinder], closure: &'p TypedLambda) -> Vec<Lending> {
        let owned = |root: BindingId| {
            (binders.iter()).any(|binder| binder.binding == root && !self.may_borrow(&binder.ty))
        };
        (self.lent_to(closure))
            .filter(|lent| owned(lent.place.root()))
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
        ty.is_held_as_view() || self.program.type_holds_borrow(ty)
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
        let position = (function.params.iter()).position(|parameter| {
            parameter.binding == returned && matches!(parameter.ty, Type::Function(..))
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
