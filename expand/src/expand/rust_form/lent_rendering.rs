use super::known_templates::{KnownTemplate, LentTextFault};
use super::lent_clause_problems::LentClauseProblems;
use super::rust_clauses::ClausedTemplate;
use crate::core::{RustClause, TypeExpr};
use crate::diagnostic::Diagnostic;
use crate::expand::Expander;
use crate::expand::problems::ExpandProblems;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct LentRendering {
    view: TypeExpr,
    text: Form,
}

impl LentRendering {
    pub(super) fn new(view: TypeExpr, text: Form) -> Self {
        Self { view, text }
    }

    pub(super) fn lower(
        self,
        expander: &mut Expander<'_>,
        shape: &Shape<'_>,
        template: &ClausedTemplate<'_>,
    ) -> Result<RustClause, Diagnostic> {
        let text = shape.string(&self.text)?;
        let value = self.value(expander, text)?;
        let passing = template.passing(expander, &value, self.text.span())?;
        Ok(RustClause {
            target: self.view,
            template: text.into(),
            passing,
        })
    }

    fn value(&self, expander: &mut Expander<'_>, text: &str) -> Result<KnownTemplate, Diagnostic> {
        let span = self.text.span();
        (expander.known_templates.lent_value(text)).map_err(|fault| match fault {
            LentTextFault::Malformed => ExpandProblems::malformed_template(span),
            LentTextFault::MutableBorrow => LentClauseProblems::mutable_borrow(span),
        })
    }
}
