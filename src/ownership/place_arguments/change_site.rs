use std::rc::Rc;

use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;

pub(in crate::ownership) struct ChangeSite {
    function: Rc<str>,
    span: Span,
}

impl ChangeSite {
    pub(in crate::ownership) fn new(function: Rc<str>, span: Span) -> Self {
        Self { function, span }
    }

    pub(in crate::ownership) fn label(self, diagnostic: Diagnostic) -> Diagnostic {
        diagnostic.with_label(Label::new(
            self.span,
            format!("`{}` changes its parameter here", self.function),
        ))
    }
}
