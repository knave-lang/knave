use super::rust_clauses::ClausedTemplate;
use crate::core::{BindingArena, RustClause, TypeExpr};
use crate::diagnostic::Diagnostic;
use crate::expand::shape::Shape;
use crate::reader::Form;

pub(super) struct LentRendering {
    view: TypeExpr,
    text: Form,
}

impl LentRendering {
    const BORROWS: [&'static str; 2] = ["&mut ", "&"];

    pub(super) fn new(view: TypeExpr, text: Form) -> Self {
        Self { view, text }
    }

    pub(super) fn lower(
        self,
        shape: &Shape<'_>,
        template: &ClausedTemplate<'_>,
        bindings: &BindingArena,
    ) -> Result<RustClause, Diagnostic> {
        let text = shape.string(&self.text)?;
        let passing = template.passing(bindings, Self::lent_value(text), self.text.span())?;
        Ok(RustClause {
            target: self.view,
            template: text.into(),
            passing,
        })
    }

    fn lent_value(text: &str) -> &str {
        (Self::BORROWS.iter())
            .find_map(|borrow| text.strip_prefix(borrow))
            .unwrap_or(text)
    }
}
