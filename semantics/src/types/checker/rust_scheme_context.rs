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
        Ok(lowered.reported_into(&mut self.reports.diagnostics))
    }

    fn clause_check(&mut self) -> ClauseCheck<'_> {
        TypeChecker::clause_check(self)
    }

    fn record_clauses(&mut self, binding: BindingId, clauses: Vec<(ClauseTarget, Rc<str>)>) {
        self.records.templates.clauses.add(binding, clauses);
    }

    fn register_template(&mut self, binding: BindingId, text: &Rc<str>, scheme: &Scheme) {
        self.records.templates.stops.note(text);
        let prelude = &self.collected.checking_facts.prelude_definitions;
        let author = prelude.template_author(binding);
        let methods = self.declarations.traits().methods();
        let name = if methods.get(&binding).is_some() {
            TemplateName::Method(binding, text, author)
        } else {
            TemplateName::Declared(binding, text, author)
        };
        let rust_types = &self.declarations.types().rust_types;
        self.records
            .templates
            .borrows
            .register(name, scheme, rust_types);
    }

    fn settle_scheme(&mut self, binding: BindingId, scheme: Scheme) {
        self.schemes.schemes.settle(binding, scheme);
    }
}

#[cfg(test)]
mod tests {
    use crate::typed_fixtures::TypedSource;
    use crate::types::PositionTie;

    #[test]
    fn a_prelude_template_ties_what_its_iterator_captures() {
        let program = TypedSource::expand("(defn main () (println (count (range 1 3))))").typed();
        let range = program
            .templates
            .borrows
            .registered()
            .find(|(binding, _)| program.bindings.get(**binding).name() == "range")
            .and_then(|(_, template)| template.ties())
            .expect("the program registers `range`");
        assert_eq!(range.tie_at(0), Some(PositionTie::Lent));
        assert_eq!(range.tie_at(1), Some(PositionTie::Lent));
    }
}
