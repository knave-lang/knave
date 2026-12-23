use std::rc::Rc;

use super::TypeChecker;
use crate::core::{BindingId, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::types::TemplateName;
use crate::types::clause_check::ClauseCheck;
use crate::types::rust_scheme_context::RustSchemeContext;
use crate::types::template_clauses::ClauseTarget;
use crate::types::ty::Scheme;

impl RustSchemeContext for TypeChecker {
    fn lower_template_reporting_unheld(
        &mut self,
        template: &RustTemplate,
        binding: BindingId,
    ) -> Result<Scheme, Diagnostic> {
        let lowered = (self.written_schemes()).lower_declared_template(template, binding)?;
        Ok(lowered.reported_into(&mut self.diagnostics))
    }

    fn clause_check(&mut self) -> ClauseCheck<'_> {
        TypeChecker::clause_check(self)
    }

    fn record_clauses(&mut self, binding: BindingId, clauses: Vec<(ClauseTarget, Rc<str>)>) {
        self.records.template_clauses.add(binding, clauses);
    }

    fn register_declared(&mut self, binding: BindingId, text: &Rc<str>, scheme: &Scheme) {
        let prelude = &self.collected.checking_facts.prelude_definitions;
        let name = TemplateName::Declared(binding, text, prelude.template_author(binding));
        let rust_types = &self.declarations.types().rust_types;
        self.records
            .template_borrows
            .register(name, scheme, rust_types);
    }

    fn settle_scheme(&mut self, binding: BindingId, scheme: Scheme) {
        self.schemes.schemes.settle(binding, scheme);
    }
}
