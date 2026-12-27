use std::rc::Rc;

use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;

pub(super) struct ChangeSite {
    function: Rc<str>,
    span: Span,
}

impl ChangeSite {
    pub(super) fn new(function: Rc<str>, span: Span) -> Self {
        Self { function, span }
    }

    pub(super) fn label(self, diagnostic: Diagnostic) -> Diagnostic {
        diagnostic.with_label(Label::new(
            self.span,
            format!("`{}` changes its parameter here", self.function),
        ))
    }
}
