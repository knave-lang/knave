use std::rc::Rc;

use super::rust_clause::RustClause;
use super::template_temporaries::TemplateTemporaries;
use super::{Native, TextSource, TypeExpr, TypeExprKind};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustTemplate {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub template: Rc<str>,
    pub type_expr: TypeExpr,
    pub clauses: Vec<RustClause>,
    pub lent: Option<Box<RustClause>>,
    pub native: Option<Native>,
    pub source: TextSource,
}

impl RustTemplate {
    pub const LENT_CLAUSE: &str = "lent";

    pub fn without_clauses(text: &str, type_expr: TypeExpr, source: TextSource) -> Self {
        Self {
            template: text.into(),
            type_expr,
            clauses: Vec::new(),
            lent: None,
            native: None,
            source,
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
        self.value_texts()
            .all(|text| TemplateTemporaries::last_in(text))
    }

    pub fn value_texts(&self) -> impl Iterator<Item = &Rc<str>> {
        std::iter::once(&self.template).chain(self.clauses.iter().map(|clause| &clause.template))
    }

    pub fn emitted_texts(&self) -> impl Iterator<Item = &Rc<str>> {
        let clauses = self.stated_clauses().map(|clause| &clause.template);
        std::iter::once(&self.template).chain(clauses)
    }

    pub fn stated_clauses(&self) -> impl Iterator<Item = &RustClause> {
        let Self {
            template: _,
            type_expr: _,
            clauses,
            lent,
            native: _,
            source: _,
        } = self;
        clauses.iter().chain(lent.as_deref())
    }
}
