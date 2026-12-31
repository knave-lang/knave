use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, Diagnostics};

pub(in crate::types) trait CollectionReports {
    fn report(&mut self, diagnostic: Diagnostic);
    fn report_all(&mut self, diagnostics: Diagnostics);
    fn fail_definitions(&mut self, bindings: impl IntoIterator<Item = BindingId>);
}
