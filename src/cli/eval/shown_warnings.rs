use crate::diagnostic::{Diagnostic, DiagnosticCode, Diagnostics};
use crate::source::{SourceId, Span};

pub struct ShownWarnings {
    forms_source: SourceId,
    enclosing: Option<SourceId>,
    module_warnings: Vec<(Option<DiagnosticCode>, Span)>,
}

impl ShownWarnings {
    pub fn new(
        forms_source: SourceId,
        enclosing: Option<SourceId>,
        module_warnings: &Diagnostics,
    ) -> Self {
        Self {
            forms_source,
            enclosing,
            module_warnings: module_warnings
                .in_source_order()
                .into_iter()
                .map(|warning| (warning.code().cloned(), warning.primary().span()))
                .collect(),
        }
    }

    pub fn shows(&self, warning: &Diagnostic) -> bool {
        warning.primary().span().source() == self.forms_source && !self.module_reported(warning)
    }

    fn module_reported(&self, warning: &Diagnostic) -> bool {
        let Some(enclosing) = self.enclosing else {
            return false;
        };
        let place = Span::new(enclosing, warning.primary().span().range());
        self.module_warnings
            .contains(&(warning.code().cloned(), place))
    }
}
