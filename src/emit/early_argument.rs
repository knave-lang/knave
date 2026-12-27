use std::rc::Rc;

use crate::core::RustTemplate;
use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub struct EarlyArgument<'a> {
    argument: &'a TypedArgument,
}

impl<'a> EarlyArgument<'a> {
    pub fn new(argument: &'a TypedArgument) -> Self {
        Self { argument }
    }

    pub fn bound(&self) -> TypedArgument {
        TypedArgument {
            value: self.argument.value.clone(),
            borrow: self.borrow_when_bound(),
        }
    }

    pub fn named(&self, temporary: &str, template: &RustTemplate) -> TypedArgument {
        let name = RustTemplate {
            template: temporary.into(),
            clauses: Vec::new(),
            ..template.clone()
        };
        TypedArgument {
            value: TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Rust(Rc::new(name))),
                ty: self.bound_type(),
                span: self.argument.value.span,
            },
            borrow: self.borrow_in_the_call(),
        }
    }

    fn borrow_when_bound(&self) -> Borrow {
        match self.argument.borrow {
            copied @ (Borrow::Deref(_) | Borrow::Collapse(_)) => copied,
            _ => Borrow::None,
        }
    }

    fn borrow_in_the_call(&self) -> Borrow {
        match self.argument.borrow {
            Borrow::Deref(_) | Borrow::Collapse(_) => Borrow::None,
            borrow => borrow,
        }
    }

    fn bound_type(&self) -> Type {
        let ty = &self.argument.value.ty;
        let removed = match self.argument.borrow {
            Borrow::Deref(layers) | Borrow::Collapse(layers) => layers,
            _ => 0,
        };
        (0..removed).fold(ty, |ty, _| ty.referent()).clone()
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::EarlyArgument;
    use crate::core::{RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::source::{SourceId, Span};
    use crate::types::{Borrow, Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

    struct EarlyFixture;

    impl EarlyFixture {
        fn template(text: &str) -> RustTemplate {
            let hole = TypeExpr::new(TypeExprKind::Hole, Self::span());
            RustTemplate::without_clauses(text, hole, TextOrigin::Written)
        }

        fn span() -> Span {
            Span::new(SourceId::new(0), 0..0)
        }

        fn doubly_borrowed_unit(borrow: Borrow) -> TypedArgument {
            let value = TypedLeaf::Rust(Rc::new(Self::template("value")));
            TypedArgument {
                value: TypedExpr {
                    kind: TypedExprKind::Leaf(value),
                    ty: Type::shared(Type::mutable(Type::unit())),
                    span: Self::span(),
                },
                borrow,
            }
        }

        fn borrows_and_type(borrow: Borrow) -> (Borrow, Borrow, Type) {
            let argument = Self::doubly_borrowed_unit(borrow);
            let early = EarlyArgument::new(&argument);
            let named = early.named("call_argument_1", &Self::template("{0}.push({1})"));
            (early.bound().borrow, named.borrow, named.value.ty)
        }
    }

    #[test]
    fn a_copy_through_a_reference_happens_when_the_argument_is_bound() {
        for borrow in [Borrow::Deref(2), Borrow::Collapse(2)] {
            let (bound, named, ty) = EarlyFixture::borrows_and_type(borrow);
            assert_eq!((bound, named, ty), (borrow, Borrow::None, Type::unit()));
        }
    }

    #[test]
    fn a_borrow_of_the_bound_value_stays_in_the_call() {
        let (bound, named, ty) = EarlyFixture::borrows_and_type(Borrow::Shared);
        assert_eq!((bound, named), (Borrow::None, Borrow::Shared));
        assert_eq!(ty, Type::shared(Type::mutable(Type::unit())));
    }
}
