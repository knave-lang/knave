use std::rc::Rc;

use super::{Bindings, StructConstructionTyping};
use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::labeled_fields::LabeledFields;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;
use crate::types::written_parameters::{WrittenExtent, WrittenParts};

pub(in crate::types) struct StructFields {
    owner: BindingId,
    declared: Vec<(Rc<str>, Type)>,
    written: WrittenParts,
}

impl StructFields {
    pub(in crate::types) fn constructed<C: StructConstructionTyping>(
        context: &C,
        binding: BindingId,
        arguments: &[Type],
    ) -> Self {
        Self {
            owner: binding,
            declared: context.instantiated_fields(binding, arguments),
            written: WrittenParts::with_fresh_arguments(&context.declared_field_types(binding)),
        }
    }

    pub(in crate::types) fn updated<C: StructConstructionTyping>(
        context: &C,
        binding: BindingId,
        arguments: &[Type],
    ) -> Self {
        Self {
            owner: binding,
            declared: context.instantiated_fields(binding, arguments),
            written: WrittenParts::of_declared(
                &context.declared_field_types(binding),
                WrittenExtent::Nowhere,
            ),
        }
    }

    pub(in crate::types) fn type_values<C: StructConstructionTyping>(
        &self,
        context: &mut C,
        given: &[(FieldLabel, Expr)],
    ) -> Result<Vec<(FieldLabel, TypedExpr)>, Diagnostic> {
        let (typed, _) = self.labeled(given).type_values(context, &self.written)?;
        let labels = given.iter().map(|(label, _)| label.clone());
        Ok(labels.zip(typed).collect())
    }

    pub(in crate::types) fn require_every_field<C: Bindings>(
        &self,
        context: &C,
        given: &[(FieldLabel, Expr)],
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.labeled(given).require_every_field(context, span)
    }

    fn labeled<'f>(&'f self, given: &'f [(FieldLabel, Expr)]) -> LabeledFields<'f> {
        LabeledFields::new(self.owner, &self.declared, given)
    }
}
