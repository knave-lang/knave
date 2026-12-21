use std::rc::Rc;

use super::StructConstructionTyping;
use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::labeled_fields::LabeledFields;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct StructFields {
    owner: String,
    declared: Vec<(Rc<str>, Type)>,
}

impl StructFields {
    pub(in crate::types) fn declared_by<C: StructConstructionTyping>(
        context: &C,
        binding: BindingId,
        arguments: &[Type],
    ) -> Self {
        Self {
            owner: context.binding_name(binding),
            declared: context.instantiated_fields(binding, arguments),
        }
    }

    pub(in crate::types) fn type_values<C: StructConstructionTyping>(
        &self,
        context: &mut C,
        given: &[(FieldLabel, Expr)],
    ) -> Result<Vec<(FieldLabel, TypedExpr)>, Diagnostic> {
        let (typed, _) = self.labeled(given).type_values(context)?;
        let labels = given.iter().map(|(label, _)| label.clone());
        Ok(labels.zip(typed).collect())
    }

    pub(in crate::types) fn require_every_field(
        &self,
        given: &[(FieldLabel, Expr)],
        span: Span,
    ) -> Result<(), Diagnostic> {
        self.labeled(given).require_every_field(span)
    }

    fn labeled<'f>(&'f self, given: &'f [(FieldLabel, Expr)]) -> LabeledFields<'f> {
        LabeledFields::new(&self.owner, &self.declared, given)
    }
}
