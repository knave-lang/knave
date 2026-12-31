use super::StructUpdateTyping;
use crate::core::{BindingId, FieldLabel, ReferenceKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::body::Expectation;
use crate::types::fields::FieldOwnerProblems;
use crate::types::forms::BorrowedStruct;
use crate::types::ty::Type;

pub(in crate::types::forms) struct UpdatedOwner<'e> {
    fields: &'e [&'e FieldLabel],
    update: Span,
    refuse_borrowed: &'e dyn Fn(&BorrowedStruct) -> Diagnostic,
}

impl<'e> UpdatedOwner<'e> {
    pub(in crate::types::forms) fn new(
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

    pub(in crate::types::forms) fn resolve<C: StructUpdateTyping>(
        &self,
        context: &mut C,
        owner: &Type,
        span: Span,
    ) -> Result<(BindingId, Vec<Type>), Diagnostic> {
        let (binding, arguments) = self.struct_of(context, owner, span)?;
        match context.field_visibility().refusal(binding, self.fields) {
            Some(private) => Err(private),
            None => Ok((binding, arguments)),
        }
    }

    fn struct_of<C: StructUpdateTyping>(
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
                Some(literal) => {
                    let shown = context.show(&literal.default_type());
                    Err(FieldOwnerProblems::literal_owner(&shown, span))
                }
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
            return Err(self.undecided(context, &candidates));
        };
        let arguments = context.fresh_arguments(*binding);
        let expected = Type::Named(*binding, arguments.clone());
        context.fit(Expectation::plain(&expected), owner, self.update)?;
        Ok((*binding, arguments))
    }

    fn undecided<C: StructUpdateTyping>(
        &self,
        context: &C,
        candidates: &[BindingId],
    ) -> Diagnostic {
        let visibility = context.field_visibility();
        let private = (candidates.is_empty())
            .then(|| visibility.refusal_of_hidden_declarer(self.fields))
            .flatten();
        private.unwrap_or_else(|| self.undeclared_or_ambiguous(context))
    }

    fn undeclared_or_ambiguous<C: StructUpdateTyping>(&self, context: &C) -> Diagnostic {
        let undeclared =
            (self.fields.iter()).find(|label| context.structs_with_fields(&[label]).is_empty());
        match undeclared {
            Some(label) => {
                let similar = context.field_visibility().closest_field(label);
                FieldOwnerProblems::undeclared(label, similar)
            }
            None => {
                let first = (self.fields.first()).expect("an update names a field");
                FieldOwnerProblems::ambiguous(&first.name, first.span)
            }
        }
    }
}
