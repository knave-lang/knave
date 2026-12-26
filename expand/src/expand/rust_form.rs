mod native_clause;
mod native_clause_problems;
mod rust_clauses;
mod template_origin;
mod word_clause;

use std::rc::Rc;

use super::Expander;
use super::shape::Shape;
use crate::core::{ExprKind, Leaf, RustTemplate};
use crate::diagnostic::Diagnostic;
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

    pub(super) fn lower(self) -> Result<ExprKind, Diagnostic> {
        let Self { expander, shape } = self;
        let items = shape.at_least(Expander::RUST_PARTS)?;
        let text = shape.string(&items[1])?;
        let template = Expander::parse_rust_template(text, items[1].span())?;
        let type_expr = expander.lower_type(&items[2])?;
        expander.check_template_type_placeholders(&template, &type_expr, items[1].span())?;
        let claused = ClausedTemplate::of(&template, &type_expr, items);
        let (native, clauses) = NativeClause::split(shape, &items[Expander::RUST_PARTS..])?;
        let native = native.named_in(&expander.modules)?;
        let clauses = expander.lower_rust_clauses(shape, &claused, &clauses)?;
        Ok(ExprKind::Leaf(Leaf::Rust(Rc::new(RustTemplate {
            template: text.into(),
            type_expr,
            clauses,
            native,
            origin: TemplateOrigin::new(expander).at_head(&items[0]),
        }))))
    }
}
