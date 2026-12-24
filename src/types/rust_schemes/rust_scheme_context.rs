use std::rc::Rc;

use crate::core::{BindingId, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::types::clause_check::ClauseCheck;
use crate::types::template_clauses::ClauseTarget;
use crate::types::ty::Scheme;

pub(in crate::types) trait RustSchemeContext {
    fn lower_template_reporting_unheld(
        &mut self,
        template: &RustTemplate,
        binding: BindingId,
    ) -> Result<Scheme, Diagnostic>;
    fn clause_check(&mut self) -> ClauseCheck<'_>;
    fn record_clauses(&mut self, binding: BindingId, clauses: Vec<(ClauseTarget, Rc<str>)>);
    fn register_template(&mut self, binding: BindingId, text: &Rc<str>, scheme: &Scheme);
    fn settle_scheme(&mut self, binding: BindingId, scheme: Scheme);
}
