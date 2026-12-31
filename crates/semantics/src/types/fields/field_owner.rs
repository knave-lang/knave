use super::field_owner_problems::FieldOwnerProblems;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::types::expectation::Expectation;
use crate::types::forms::FieldOwnerTyping;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct FieldOwner<'e> {
    value: &'e TypedExpr,
    label: &'e FieldLabel,
}

impl<'e> FieldOwner<'e> {
    pub(in crate::types) fn new(value: &'e TypedExpr, label: &'e FieldLabel) -> Self {
        Self { value, label }
    }

    pub(in crate::types) fn resolve<C: FieldOwnerTyping>(
        &self,
        context: &mut C,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        match self.referent(context) {
            Type::Named(binding, arguments) if context.is_struct(binding) => {
                Ok((binding, arguments))
            }
            Type::Var(var) => match context.literal_kind(var) {
                Some(literal) => {
                    let shown = context.show(&literal.default_type());
                    Err(FieldOwnerProblems::literal_owner(&shown, self.value.span))
                }
                None => self.only_declaring_struct(context, &Type::Var(var)),
            },
            other => {
                let shown = context.show(&other);
                Err(context
                    .field_bounds()
                    .unbound_read(&shown, self.value, self.label))
            }
        }
    }

    fn referent<C: FieldOwnerTyping>(&self, context: &C) -> Type {
        let mut owner = context.shallow(&self.value.ty);
        while let Type::Ref(_, inner) | Type::Mut(_, inner) = owner {
            owner = context.shallow(&inner);
        }
        owner
    }

    fn only_declaring_struct<C: FieldOwnerTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        match context.open_field_reads().only_owner(self.label) {
            Some(pinned) => {
                let arguments = context.fresh_arguments(pinned.binding());
                let expected = pinned.owner_type(arguments.clone());
                context.fit(Expectation::plain(&expected), owner, self.label.span)?;
                Ok((pinned.binding(), arguments))
            }
            None => {
                let similar = context.field_visibility().closest_field(self.label);
                Err(FieldOwnerProblems::undeclared(self.label, similar))
            }
        }
    }
}
