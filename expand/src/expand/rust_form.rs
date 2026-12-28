mod lent_clause;
mod lent_clause_problems;
mod lent_rendering;
mod native_clause;
mod native_clause_problems;
mod rust_clauses;
mod template_origin;
mod template_types;
mod type_placeholders;

use std::rc::Rc;

use super::Expander;
use super::shape::Shape;
use crate::core::{ExprKind, Leaf, ParsedTemplate, RustClause, RustTemplate};
use crate::diagnostic::Diagnostic;
use crate::reader::Form;
use lent_clause::LentClause;
use lent_rendering::LentRendering;
use native_clause::NativeClause;
use rust_clauses::ClausedTemplate;
pub(super) use template_origin::TemplateOrigin;
use template_types::TemplateTypes;
use type_placeholders::TypePlaceholders;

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
        let native_clause = NativeClause::new(self.shape, &self.expander.modules);
        let (native, mut stated) = native_clause.split(items)?;
        let lent = LentClause::take_from(&mut stated, self.shape)?;
        let types = self.lower_types(&template, items, lent)?;
        let claused = ClausedTemplate::of(&template, &types.template, items);
        let (clauses, lent) =
            self.lower_clauses(&claused, &stated[Expander::RUST_PARTS..], types.lent)?;
        Ok(ExprKind::Leaf(Leaf::Rust(Rc::new(RustTemplate {
            template: text.into(),
            type_expr: types.template,
            clauses,
            lent: lent.map(Box::new),
            native,
            origin: TemplateOrigin::new(self.expander).at_head(&items[0]),
        }))))
    }

    fn lower_types(
        &mut self,
        template: &ParsedTemplate,
        items: &[Form],
        lent: Option<LentClause>,
    ) -> Result<TemplateTypes, Diagnostic> {
        let types = TemplateTypes::lower(self.expander, &items[2], lent)?;
        TypePlaceholders::new(&self.expander.tables.bindings, &types.template)
            .check(template, items[1].span())?;
        Ok(types)
    }

    fn lower_clauses(
        &mut self,
        claused: &ClausedTemplate<'_>,
        clauses: &[Form],
        lent: Option<LentRendering>,
    ) -> Result<(Vec<RustClause>, Option<RustClause>), Diagnostic> {
        let clauses = (self.expander).lower_rust_clauses(self.shape, claused, clauses)?;
        let lent = lent
            .map(|lent| lent.lower(self.shape, claused, &self.expander.tables.bindings))
            .transpose()?;
        Ok((clauses, lent))
    }
}
