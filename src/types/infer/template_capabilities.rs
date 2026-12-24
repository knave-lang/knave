use std::rc::Rc;

use crate::core::RustTemplate;
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::checker::TypeChecker;
use crate::types::forms::TemplateSchemes;
use crate::types::templates::TemplateName;
use crate::types::ty::Scheme;

impl TemplateSchemes for TypeChecker {
    fn lower_template(&mut self, template: &RustTemplate) -> Result<Scheme, Diagnostic> {
        let lowered = self.written_schemes().lower_inline_template(template)?;
        Ok(lowered.reported_into(&mut self.reports.diagnostics))
    }

    fn register_inline(&mut self, text: &Rc<str>, scheme: &Scheme) {
        let rust_types = &self.declarations.types().rust_types;
        self.records
            .template_borrows
            .register(TemplateName::Inline(text), scheme, rust_types);
    }

    fn record_inline_template(&mut self, span: Span) {
        let is_of_the_prelude = self
            .collected
            .call_origins
            .is_introduced_by_the_prelude(span);
        if !is_of_the_prelude {
            self.records.macros.record_program_template(span);
        }
    }
}
