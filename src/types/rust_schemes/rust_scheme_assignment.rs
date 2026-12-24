use std::rc::Rc;

use super::rust_scheme_context::RustSchemeContext;
use crate::core::{BindingId, ExprKind, Leaf, RustClause, RustTemplate, TypeExpr, TypeExprKind};
use crate::diagnostic::Diagnostic;
use crate::types::collection_capabilities::{CollectionReports, DeclarationLowerings};
use crate::types::graph::Definition;
use crate::types::template_clauses::ClauseTarget;
use crate::types::ty::{Bound, Scheme};

pub(in crate::types) struct RustSchemeAssignment<'c, C> {
    context: &'c mut C,
}

impl<'c, C> RustSchemeAssignment<'c, C>
where
    C: CollectionReports + DeclarationLowerings + RustSchemeContext,
{
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        Self { context }
    }

    pub(in crate::types) fn assign_rust_scheme(&mut self, member: &Definition) -> bool {
        let ExprKind::Leaf(Leaf::Rust(template)) = member.value.kind() else {
            return false;
        };
        let scheme = self.declared_scheme(template, member.binding);
        self.collect_clauses(member.binding, template, &scheme);
        (self.context).register_template(member.binding, &template.template, &scheme);
        self.context.settle_scheme(member.binding, scheme);
        true
    }

    fn declared_scheme(&mut self, template: &RustTemplate, binding: BindingId) -> Scheme {
        let lowered = self
            .context
            .lower_template_reporting_unheld(template, binding);
        lowered.unwrap_or_else(|diagnostic| {
            self.context.report(diagnostic);
            self.context.generic_declarations().failed_scheme()
        })
    }

    fn collect_clauses(&mut self, binding: BindingId, template: &RustTemplate, scheme: &Scheme) {
        let lowered = template
            .clauses
            .iter()
            .map(|clause| self.lowered_clause(clause))
            .collect::<Result<Vec<_>, Diagnostic>>();
        match lowered {
            Ok(clauses) => {
                let problems = (self.context.clause_check()).problems(scheme, template, &clauses);
                self.context.report_all(problems);
                self.context.record_clauses(binding, clauses);
            }
            Err(diagnostic) => self.context.report(diagnostic),
        }
    }

    fn lowered_clause(
        &mut self,
        clause: &RustClause,
    ) -> Result<(ClauseTarget, Rc<str>), Diagnostic> {
        let target = self.clause_target(&clause.target)?;
        Ok((target, Rc::clone(&clause.template)))
    }

    fn clause_target(&mut self, written: &TypeExpr) -> Result<ClauseTarget, Diagnostic> {
        if let TypeExprKind::Trait(binding) = written.kind() {
            return Ok(ClauseTarget::Trait(Bound::plain(*binding)));
        }
        let lowered = (self.context.written_types()).lower_without_generics(written)?;
        Ok(ClauseTarget::Type(lowered))
    }
}
