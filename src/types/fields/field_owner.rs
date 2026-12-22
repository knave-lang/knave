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
                None => self.unique_or_request_trait(context, &Type::Var(var)),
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

    fn unique_or_request_trait<C: FieldOwnerTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        let candidates = context.open_field_reads().candidates(self.label);
        match candidates.as_slice() {
            [binding] => {
                let arguments = context.fresh_arguments(*binding);
                let expected = Type::Named(*binding, arguments.clone());
                context.fit(Expectation::plain(&expected), owner, self.label.span)?;
                Ok((*binding, arguments))
            }
            [] => Err(FieldOwnerProblems::undeclared(
                self.label,
                context.closest_declared_field(&self.label.name),
            )),
            _ => {
                context.open_field_reads().request(&self.label.name);
                Err(FieldOwnerProblems::ambiguous(
                    &self.label.name,
                    self.label.span,
                ))
            }
        }
    }
}
