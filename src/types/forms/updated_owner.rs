use super::StructUpdateTyping;
use crate::core::{BindingId, FieldLabel, ReferenceKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::fields::FieldOwnerProblems;
use crate::types::problems::BorrowedStruct;
use crate::types::ty::Type;

pub(super) struct UpdatedOwner<'e> {
    fields: &'e [&'e FieldLabel],
    update: Span,
    refuse_borrowed: &'e dyn Fn(&BorrowedStruct) -> Diagnostic,
}

impl<'e> UpdatedOwner<'e> {
    pub(super) fn new(
        fields: &'e [&'e FieldLabel],
        update: Span,
        refuse_borrowed: &'e dyn Fn(&BorrowedStruct) -> Diagnostic,
    ) -> Self {
        Self {
            fields,
            update,
            refuse_borrowed,
        }
    }

    pub(super) fn resolve<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        owner: &Type,
        span: Span,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        match context.resolve(owner) {
            Type::Named(binding, arguments) if context.is_struct(binding) => {
                Ok((binding, arguments))
            }
            Type::Var(var) => match context.literal_kind(var) {
                Some(literal) => Err(FieldOwnerProblems::literal_owner(literal, span)),
                None => self.owner_of_fields(context, &Type::Var(var)),
            },
            other => Err(match Self::borrowed_struct(context, &other) {
                Some(borrowed) => (self.refuse_borrowed)(&borrowed),
                None => context.unbound_update(&other, span),
            }),
        }
    }

    fn borrowed_struct<C: StructUpdateTyping>(context: &C, owner: &Type) -> Option<BorrowedStruct> {
        let (access, reached) = Self::behind_borrows(owner);
        (context.names_struct(reached)).then(|| BorrowedStruct {
            name: context.show(reached),
            written: context.pasted_as_code(reached),
            shown: context.show(owner),
            access,
        })
    }

    fn behind_borrows(ty: &Type) -> (ReferenceKind, &Type) {
        match ty {
            Type::Ref(_, inner) => {
                let (_, reached) = Self::behind_borrows(inner);
                (ReferenceKind::Shared, reached)
            }
            Type::Mut(_, inner) => Self::behind_borrows(inner),
            reached => (ReferenceKind::Mutable, reached),
        }
    }

    fn owner_of_fields<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        owner: &Type,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        let candidates = context.structs_with_fields(self.fields);
        let [binding] = candidates.as_slice() else {
            return Err(self.undecided(context));
        };
        let arguments = context.fresh_arguments(*binding);
        let expected = Type::Named(*binding, arguments.clone());
        context.fit(Expectation::plain(&expected), owner, self.update)?;
        Ok((*binding, arguments))
    }

    fn undecided<C: StructUpdateTyping>(&self, context: &C) -> Diagnostic {
        let undeclared =
            (self.fields.iter()).find(|label| context.structs_with_fields(&[label]).is_empty());
        match undeclared {
            Some(label) => {
                let similar = context.closest_declared_field(&label.name);
                FieldOwnerProblems::undeclared(label, similar)
            }
            None => {
                let first = (self.fields.first()).expect("an update names a field");
                FieldOwnerProblems::ambiguous(&first.name, first.span)
            }
        }
    }
}
