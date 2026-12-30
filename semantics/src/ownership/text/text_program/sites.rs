use rustc_hash::FxHashMap;

use crate::ownership::text::text_program::site::Site;
use crate::source::Span;
use crate::types::{TypedExpr, TypedModule};

#[derive(Default)]
pub struct Sites {
    ordinals: FxHashMap<*const TypedExpr, usize>,
    seen: FxHashMap<Span, usize>,
}

impl Sites {
    pub fn of(modules: &[TypedModule]) -> Self {
        let mut sites = Self::default();
        (modules.iter())
            .flat_map(|module| &module.definitions)
            .for_each(|definition| sites.number(&definition.value));
        sites
    }

    pub fn site(&self, expr: &TypedExpr) -> Site {
        match self.ordinals.get(&std::ptr::from_ref(expr)) {
            Some(ordinal) => Site::numbered(expr.span, *ordinal),
            None => Site::from(expr.span),
        }
    }

    fn number(&mut self, expr: &TypedExpr) {
        let seen = self.seen.entry(expr.span).or_default();
        self.ordinals.insert(std::ptr::from_ref(expr), *seen);
        *seen += 1;
        for child in expr.children() {
            self.number(child);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Sites;
    use crate::core::Literal;
    use crate::ownership::text::flow_fixture::FlowFixture;
    use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf};

    struct SharedSpan;

    impl SharedSpan {
        fn text(text: &str) -> TypedExpr {
            TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::String(text.into()))),
                ty: Type::str_ref(),
                span: FlowFixture::span(1),
            }
        }
    }

    #[test]
    fn two_expressions_that_a_macro_writes_at_one_span_are_two_sites() {
        let (first, second) = (SharedSpan::text("a"), SharedSpan::text("b"));
        let mut sites = Sites::default();
        sites.number(&first);
        sites.number(&second);
        assert_ne!(sites.site(&first), sites.site(&second));
        assert_eq!(sites.site(&first), sites.site(&first));
    }
}
