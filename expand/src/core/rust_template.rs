use std::rc::Rc;

use super::rust_clause::RustClause;
use super::template_temporaries::TemplateTemporaries;
use super::{Native, TextOrigin, TypeExpr, TypeExprKind};

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct RustTemplate {
    #[serde(deserialize_with = "crate::shared_text::SharedText::decode")]
    pub template: Rc<str>,
    pub type_expr: TypeExpr,
    pub clauses: Vec<RustClause>,
    pub lent: Option<Box<RustClause>>,
    pub native: Option<Native>,
    pub origin: TextOrigin,
}

impl RustTemplate {
    pub const LENT_CLAUSE: &str = "lent";

    pub fn without_clauses(text: &str, type_expr: TypeExpr, origin: TextOrigin) -> Self {
        Self {
            template: text.into(),
            type_expr,
            clauses: Vec::new(),
            lent: None,
            native: None,
            origin,
        }
    }

    pub fn has_written_type(&self) -> bool {
        !matches!(self.type_expr.kind(), TypeExprKind::Hole)
    }

    pub fn has_a_type_left_out_of(written: &TypeExpr) -> bool {
        match written.where_body().kind() {
            TypeExprKind::Hole => true,
            TypeExprKind::Named(_, arguments) => arguments.iter().any(Self::has_a_type_left_out_of),
            TypeExprKind::Function(_, parameters, result) => {
                parameters.iter().any(Self::has_a_type_left_out_of)
                    || Self::has_a_type_left_out_of(result)
            }
            TypeExprKind::Reference(_, _, inner) => Self::has_a_type_left_out_of(inner),
            TypeExprKind::Primitive(_)
            | TypeExprKind::Where(..)
            | TypeExprKind::With(..)
            | TypeExprKind::Trait(_) => false,
        }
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

    pub fn stated_clauses(&self) -> impl Iterator<Item = &RustClause> {
        self.clauses.iter().chain(self.lent.as_deref())
    }
}

#[cfg(test)]
mod tests {
    use super::{RustTemplate, TypeExpr, TypeExprKind};
    use crate::core::{BindingId, ClosureKind, PrimitiveType, ReferenceKind};
    use crate::source::{SourceId, Span};

    struct WrittenType;

    impl WrittenType {
        fn of(kind: TypeExprKind) -> TypeExpr {
            TypeExpr::new(kind, Span::new(SourceId::new(0), 0..0))
        }

        fn number() -> TypeExpr {
            Self::of(TypeExprKind::Primitive(PrimitiveType::I64))
        }

        fn each_holding(part: &TypeExpr) -> [TypeExpr; 4] {
            let number = Self::number();
            let list = BindingId::from_index(0);
            let function = |parameter: &TypeExpr, result: &TypeExpr| {
                let parameters = vec![parameter.clone()];
                TypeExprKind::Function(ClosureKind::Fn, parameters, Box::new(result.clone()))
            };
            [
                TypeExprKind::Named(list, vec![part.clone()]),
                TypeExprKind::Reference(ReferenceKind::Shared, None, Box::new(part.clone())),
                function(part, &number),
                function(&number, part),
            ]
            .map(Self::of)
        }
    }

    #[test]
    fn a_hole_leaves_a_type_out_of_each_type_that_holds_it() {
        let hole = WrittenType::of(TypeExprKind::Hole);
        assert!(RustTemplate::has_a_type_left_out_of(&hole));
        for written in WrittenType::each_holding(&hole) {
            assert!(RustTemplate::has_a_type_left_out_of(&written));
        }
    }

    #[test]
    fn a_type_without_a_hole_leaves_no_type_out() {
        for written in WrittenType::each_holding(&WrittenType::number()) {
            assert!(!RustTemplate::has_a_type_left_out_of(&written));
        }
    }
}
