use std::rc::Rc;

use crate::core::{BindingId, Expr, FieldLabel};
use crate::diagnostic::{Diagnostic, SimilarName};
use crate::source::Span;
use crate::types::body::Expectation;
use crate::types::fields::FieldOrder;
use crate::types::forms::{Bindings, ExpectedChildTyping};
use crate::types::problems::TypeProblems;
use crate::types::signatures::WrittenParts;
use crate::types::ty::Type;
use crate::types::typed::TypedExpr;

pub(in crate::types) struct LabeledFields<'f> {
    owner: BindingId,
    declared: &'f [(Rc<str>, Type)],
    given: &'f [(FieldLabel, Expr)],
}

impl<'f> LabeledFields<'f> {
    pub(in crate::types) fn new(
        owner: BindingId,
        declared: &'f [(Rc<str>, Type)],
        given: &'f [(FieldLabel, Expr)],
    ) -> Self {
        Self {
            owner,
            declared,
            given,
        }
    }

    pub(in crate::types) fn type_values<C: Bindings + ExpectedChildTyping>(
        &self,
        context: &mut C,
        written: &WrittenParts,
    ) -> Result<(Vec<TypedExpr>, FieldOrder), Diagnostic> {
        let mut typed = Vec::new();
        let mut order = Vec::new();
        for (written_position, (_, value)) in self.given.iter().enumerate() {
            let (position, field_type) = self.declared_field(context, written_position)?;
            let expectation = Expectation::plain(field_type).with_extent(written.at(position));
            typed.push(context.type_child_against(value, expectation)?);
            order.push(position);
        }
        Ok((typed, FieldOrder::of(order)))
    }

    fn declared_field<C: Bindings>(
        &self,
        context: &C,
        written_position: usize,
    ) -> Result<(usize, &'f Type), Diagnostic> {
        let position = self.declared_position(context, written_position)?;
        Ok((position, &self.declared[position].1))
    }

    fn declared_position<C: Bindings>(
        &self,
        context: &C,
        written_position: usize,
    ) -> Result<usize, Diagnostic> {
        let label = &self.given[written_position].0;
        if let Some((first, _)) = self.given[..written_position]
            .iter()
            .find(|(earlier, _)| earlier.name == label.name)
        {
            return Err(TypeProblems::repeated_field(
                &context.shown_name(self.owner),
                label,
                first.span,
            ));
        }
        self.declared
            .iter()
            .position(|(name, _)| *name == label.name)
            .ok_or_else(|| self.unknown_field(context, label))
    }

    pub(in crate::types) fn require_every_field<C: Bindings>(
        &self,
        context: &C,
        span: Span,
    ) -> Result<(), Diagnostic> {
        let missing: Vec<Rc<str>> = self
            .declared
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| !self.given.iter().any(|(label, _)| label.name == *name))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        Err(TypeProblems::missing_fields(
            &context.shown_name(self.owner),
            &missing,
            span,
        ))
    }

    fn unknown_field<C: Bindings>(&self, context: &C, label: &FieldLabel) -> Diagnostic {
        let names: Vec<Rc<str>> = self.declared.iter().map(|(name, _)| name.clone()).collect();
        TypeProblems::unknown_field(
            &context.shown_name(self.owner),
            label,
            SimilarName::closest(&label.name, &names),
        )
    }
}
