use std::rc::Rc;

use super::text_views::TextViewRow;
use crate::core::{TextView, WhereBinders};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::ty::Scheme;
use crate::types::written_type_lowering::WrittenTypeLowering;

pub struct TextViewDeclaration<'v> {
    view: &'v TextView,
    span: Span,
}

impl<'v> TextViewDeclaration<'v> {
    pub fn new(view: &'v TextView, span: Span) -> Self {
        Self { view, span }
    }

    pub fn row(&self, lowering: &mut WrittenTypeLowering<'_>) -> Result<TextViewRow, Diagnostic> {
        let template = Rc::clone(&self.view.template);
        let spans = (self.span, self.view.lent().span());
        Ok(TextViewRow::new(self.scheme(lowering)?, template, spans))
    }

    fn scheme(&self, lowering: &mut WrittenTypeLowering<'_>) -> Result<Scheme, Diagnostic> {
        let written = &self.view.template.type_expr;
        let binders = lowering.lower_binders(WhereBinders::of(written))?;
        Ok(Scheme {
            body: lowering.lower_type(written.where_body(), &binders.scope)?,
            lifetimes: binders.lifetimes,
            params: binders.params,
        })
    }
}
