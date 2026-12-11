mod text_view_problems;

use std::rc::Rc;

use super::ty::Type;
use crate::core::{PrimitiveType, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use text_view_problems::TextViewProblems;

#[derive(Default)]
pub struct TextViews {
    rows: Vec<TextViewRow>,
}

pub(super) struct TextViewRow {
    pub(super) lent: Type,
    pub(super) template: Rc<RustTemplate>,
    pub(super) span: Span,
    pub(super) lent_span: Span,
}

impl TextViews {
    pub(super) fn add(&mut self, row: TextViewRow) -> Result<(), Diagnostic> {
        if !Self::is_lent_text(&row.lent) {
            return Err(TextViewProblems::no_lent_text(row.lent_span));
        }
        if let Some(first) = self.rows.iter().find(|first| first.lent == row.lent) {
            return Err(TextViewProblems::second_row(row.span, first.span));
        }
        self.rows.push(row);
        Ok(())
    }

    fn is_lent_text(lent: &Type) -> bool {
        matches!(lent, Type::Ref(_, text) if **text == Type::Primitive(PrimitiveType::String))
    }

    pub(super) fn template_viewing(&self, lent: &Type) -> Option<&Rc<RustTemplate>> {
        let lent = lent.without_written_lifetimes();
        self.rows
            .iter()
            .find(|row| row.lent == lent)
            .map(|row| &row.template)
    }
}
