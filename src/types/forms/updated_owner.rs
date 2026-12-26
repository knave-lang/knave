use super::StructUpdateTyping;
use crate::core::{BindingId, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::fields::FieldOwnerProblems;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;

pub(super) struct UpdatedOwner<'e> {
    fields: &'e [&'e FieldLabel],
    update: Span,
}

impl<'e> UpdatedOwner<'e> {
    pub(super) fn new(fields: &'e [&'e FieldLabel], update: Span) -> Self {
        Self { fields, update }
    }

    pub(super) fn resolve<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        owner: &Type,
        span: Span,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        match context.shallow(owner) {
            Type::Named(binding, arguments) if context.is_struct(binding) => {
                Ok((binding, arguments))
            }
            open @ Type::Var(_) => self.owner_of_fields(context, &open),
            Type::Ref(_, inner) | Type::Mut(_, inner) if context.names_struct(&inner) => Err(
                TypeProblems::borrowed_update_base(&context.show(&inner), span),
            ),
            other => Err(context.unbound_update(&other, span)),
        }
    }

    fn owner_of_fields<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        let candidates = context.structs_with_fields(self.fields);
        let [binding] = candidates.as_slice() else {
            let first = self
                .fields
                .first()
                .expect("the expander requires a field in an update");
            return Err(FieldOwnerProblems::ambiguous(&first.name, first.span));
        };
        let arguments = context.fresh_arguments(*binding);
        let expected = Type::Named(*binding, arguments.clone());
        context.fit(Expectation::plain(&expected), owner, self.update)?;
        Ok((*binding, arguments))
    }
}
