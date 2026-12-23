use std::rc::Rc;

use super::clause_check::ClauseCheck;
use super::template_clauses::ClauseTarget;
use super::ty::Scheme;
use crate::core::{BindingId, RustTemplate};
use crate::diagnostic::Diagnostic;

pub(super) trait RustSchemeContext {
    fn lower_template_reporting_unheld(
        &mut self,
        template: &RustTemplate,
        binding: BindingId,
    ) -> Result<Scheme, Diagnostic>;
    fn clause_check(&mut self) -> ClauseCheck<'_>;
    fn record_clauses(&mut self, binding: BindingId, clauses: Vec<(ClauseTarget, Rc<str>)>);
    fn register_declared(&mut self, binding: BindingId, text: &Rc<str>, scheme: &Scheme);
    fn settle_scheme(&mut self, binding: BindingId, scheme: Scheme);
}
