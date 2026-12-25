use std::rc::Rc;

use super::template_temporaries::TemplateTemporaries;
use super::{ClausePassing, TextOrigin, TypeExpr, TypeExprKind};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustTemplate {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub template: Rc<str>,
    pub type_expr: TypeExpr,
    pub clauses: Vec<RustClause>,
    pub origin: TextOrigin,
}

impl RustTemplate {
    pub fn without_clauses(text: &str, type_expr: TypeExpr, origin: TextOrigin) -> Self {
        Self {
            template: text.into(),
            type_expr,
            clauses: Vec::new(),
            origin,
        }
    }

    pub fn has_written_type(&self) -> bool {
        !matches!(self.type_expr.kind(), TypeExprKind::Hole)
    }

    pub fn takes_a_function(&self, position: usize) -> bool {
        let TypeExprKind::Function(_, parameters, _) = self.type_expr.where_body().kind() else {
            return false;
        };
        (parameters.get(position))
            .is_some_and(|parameter| matches!(parameter.kind(), TypeExprKind::Function(..)))
    }

    pub fn keeps_temporaries(&self) -> bool {
        self.texts().all(|text| TemplateTemporaries::last_in(text))
    }

    pub fn texts(&self) -> impl Iterator<Item = &Rc<str>> {
        std::iter::once(&self.template).chain(self.clauses.iter().map(|clause| &clause.template))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustClause {
    pub target: TypeExpr,
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub template: Rc<str>,
    pub passing: ClausePassing,
}
