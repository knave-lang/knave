mod native_clause;
mod native_clause_problems;
mod rust_clauses;
mod template_origin;
mod word_clause;

use std::rc::Rc;

use super::Expander;
use super::shape::Shape;
use crate::core::{ExprKind, Leaf, Native, RustClause, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;
use native_clause::NativeClause;
use rust_clauses::ClausedTemplate;
pub(super) use template_origin::TemplateOrigin;
pub(super) use word_clause::WordClause;

pub(super) struct RustForm<'e, 'x, 's, 'f> {
    expander: &'e mut Expander<'x>,
    shape: &'s Shape<'f>,
}

impl<'e, 'x, 's, 'f> RustForm<'e, 'x, 's, 'f> {
    pub(super) fn new(expander: &'e mut Expander<'x>, shape: &'s Shape<'f>) -> Self {
        Self { expander, shape }
    }

    pub(super) fn lower(mut self) -> Result<ExprKind, Diagnostic> {
        let items = self.shape.at_least(Expander::RUST_PARTS)?;
        let text = self.shape.string(&items[1])?;
        let template = Expander::parse_rust_template(text, items[1].span())?;
        let type_expr = self.expander.lower_type(&items[2])?;
        self.expander
            .check_template_type_placeholders(&template, &type_expr, items[1].span())?;
        let claused = ClausedTemplate::of(&template, &type_expr, items);
        let (native, clauses) = self.lower_clauses(&claused, &items[Expander::RUST_PARTS..])?;
        Ok(ExprKind::Leaf(Leaf::Rust(Rc::new(RustTemplate {
            template: text.into(),
            type_expr,
            clauses,
            native,
            origin: TemplateOrigin::new(self.expander).at_head(&items[0]),
        }))))
    }

    fn lower_clauses(
        &mut self,
        claused: &ClausedTemplate<'_>,
        written: &[Form],
    ) -> Result<(Option<Native>, Vec<RustClause>), Diagnostic> {
        let (native, clauses) = NativeClause::split(self.shape, written)?;
        let native = native.named_in(&self.expander.modules)?;
        let clauses = self
            .expander
            .lower_rust_clauses(self.shape, claused, &clauses)?;
        Ok((native, clauses))
    }
}
