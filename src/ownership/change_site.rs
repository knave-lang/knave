use std::rc::Rc;

use crate::diagnostic::{Diagnostic, Label};
use crate::source::Span;

pub struct ChangeSite {
    pub function: Rc<str>,
    pub span: Span,
}

impl ChangeSite {
    pub(super) fn label_in(diagnostic: Diagnostic, change: Option<Self>) -> Diagnostic {
        match change {
            Some(change) => diagnostic.with_label(Label::new(
                change.span,
                format!("`{}` changes its parameter here", change.function),
            )),
            None => diagnostic,
        }
    }
}
