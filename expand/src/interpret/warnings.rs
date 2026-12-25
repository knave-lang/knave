use crate::diagnostic::Diagnostic;
use crate::source::Span;

pub trait Warnings {
    fn report_warning(&mut self, warning: Diagnostic);

    fn is_folder(&self, _culprit: Span) -> bool {
        false
    }
}
