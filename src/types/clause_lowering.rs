use std::rc::Rc;

use super::template_clauses::ClauseTarget;
use super::ty::Bound;
use super::written_type_lowering::WrittenTypeLowering;
use crate::core::{RustClause, RustTemplate, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostic;

pub(super) struct ClauseLowering<'l> {
    types: WrittenTypeLowering<'l>,
}

impl<'l> ClauseLowering<'l> {
    pub(super) fn new(types: WrittenTypeLowering<'l>) -> Self {
        Self { types }
    }

    pub(super) fn lower(
        &mut self,
        template: &RustTemplate,
    ) -> Result<Vec<(ClauseTarget, Rc<str>)>, Diagnostic> {
        let clauses = template.clauses.iter();
        clauses.map(|clause| self.lower_clause(clause)).collect()
    }

    fn lower_clause(&mut self, clause: &RustClause) -> Result<(ClauseTarget, Rc<str>), Diagnostic> {
        let target = self.lower_target(&clause.target)?;
        Ok((target, Rc::clone(&clause.template)))
    }

    fn lower_target(&mut self, written: &TypeExpr) -> Result<ClauseTarget, Diagnostic> {
        match written.kind() {
            TypeExprKind::Trait(binding) => Ok(ClauseTarget::Trait(Bound::plain(*binding))),
            _ => (self.types.lower_without_generics(written)).map(ClauseTarget::Type),
        }
    }
}
