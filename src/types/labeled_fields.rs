use std::rc::Rc;

use crate::core::{Expr, FieldLabel};
use crate::diagnostic::{Diagnostic, SimilarName};
use crate::source::Span;
use crate::types::problems::TypeProblems;
use crate::types::ty::Type;

pub(super) struct LabeledFields<'f> {
    owner: &'f str,
    declared: &'f [(Rc<str>, Type)],
    given: &'f [(FieldLabel, Expr)],
}

impl<'f> LabeledFields<'f> {
    pub(super) fn new(
        owner: &'f str,
        declared: &'f [(Rc<str>, Type)],
        given: &'f [(FieldLabel, Expr)],
    ) -> Self {
        Self {
            owner,
            declared,
            given,
        }
    }

    pub(super) fn declared_field(
        &self,
        written_position: usize,
    ) -> Result<(usize, &'f Type), Diagnostic> {
        let position = self.declared_position(written_position)?;
        Ok((position, &self.declared[position].1))
    }

    fn declared_position(&self, written_position: usize) -> Result<usize, Diagnostic> {
        let label = &self.given[written_position].0;
        if let Some((first, _)) = self.given[..written_position]
            .iter()
            .find(|(earlier, _)| earlier.name == label.name)
        {
            return Err(TypeProblems::repeated_field(self.owner, label, first.span));
        }
        self.declared
            .iter()
            .position(|(name, _)| *name == label.name)
            .ok_or_else(|| self.unknown_field(label))
    }

    pub(super) fn require_every_field(&self, span: Span) -> Result<(), Diagnostic> {
        let missing: Vec<Rc<str>> = self
            .declared
            .iter()
            .map(|(name, _)| name.clone())
            .filter(|name| !self.given.iter().any(|(label, _)| label.name == *name))
            .collect();
        if missing.is_empty() {
            return Ok(());
        }
        Err(TypeProblems::missing_fields(self.owner, &missing, span))
    }

    fn unknown_field(&self, label: &FieldLabel) -> Diagnostic {
        let names: Vec<Rc<str>> = self.declared.iter().map(|(name, _)| name.clone()).collect();
        TypeProblems::unknown_field(self.owner, label, SimilarName::closest(&label.name, &names))
    }
}
