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
                Some(literal) => Err(FieldOwnerProblems::literal_owner(literal, self.value.span)),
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
            None => Err(self.no_declaring_struct(context)),
        }
    }

    fn no_declaring_struct<C: FieldOwnerTyping>(&self, context: &C) -> Diagnostic {
        (context.field_visibility())
            .refusal_of_hidden_declarer(&[self.label])
            .unwrap_or_else(|| {
                FieldOwnerProblems::undeclared(
                    self.label,
                    context.closest_declared_field(self.label),
                )
            })
    }
}
