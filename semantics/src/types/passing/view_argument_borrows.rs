use crate::types::body_held_types::BodyHeldTypes;
use crate::types::declarations::TypeDeclarations;
use crate::types::held_view_borrow::{HeldViewBorrow, PassedReference};
use crate::types::ty::Type;
use crate::types::typed::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
use crate::types::unification::Unifier;

pub(in crate::types) struct ViewArgumentBorrows<'a> {
    types: &'a TypeDeclarations,
    body_held_types: &'a BodyHeldTypes,
    unifier: &'a Unifier,
}

impl<'a> ViewArgumentBorrows<'a> {
    pub(in crate::types) fn new(
        types: &'a TypeDeclarations,
        body_held_types: &'a BodyHeldTypes,
        unifier: &'a Unifier,
    ) -> Self {
        Self {
            types,
            body_held_types,
            unifier,
        }
    }

    pub(in crate::types) fn write_borrows(
        &self,
        callee: &mut TypedExpr,
        arguments: &mut [TypedArgument],
    ) {
        if let TypedExprKind::Leaf(TypedLeaf::Rust(_)) = callee.kind {
            return;
        }
        let Some(parameters) = callee.ty.parameters() else {
            return;
        };
        let views = HeldViewBorrow::new(self.types);
        let positions = views.borrowed_positions(parameters, arguments, |passed| {
            self.callee_holds(callee, passed)
        });
        HeldViewBorrow::write_borrows(&mut callee.ty, arguments, &positions);
    }

    fn callee_holds(&self, callee: &TypedExpr, passed: &PassedReference<'_>) -> bool {
        !matches!(passed.referent, Type::Generic(_))
            && (self.body_held_types).call_holds(callee, passed.passed, self.unifier)
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use crate::core::{PrimitiveType, RustTemplate, TextOrigin, TypeExpr, TypeExprKind};
    use crate::types::passing::PassingFixture;
    use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::{ClosureKind, Type};

    struct ViewBorrowFixture {
        passing: PassingFixture,
    }

    impl ViewBorrowFixture {
        const TEMPLATE: &str = "fallback({0}, {1})";

        fn new() -> Self {
            Self {
                passing: PassingFixture::new(),
            }
        }

        fn view() -> Type {
            Type::shared(Type::Primitive(PrimitiveType::Str))
        }

        fn holding_callee(&self, leaf: TypedLeaf) -> TypedExpr {
            let held = Type::Named(self.passing.binding("option"), vec![Self::view()]);
            let parameters = vec![Type::shared(Self::view()), held];
            TypedExpr {
                kind: TypedExprKind::Leaf(leaf),
                ty: Type::Function(ClosureKind::Fn, parameters, Box::new(Type::unit())),
                span: PassingFixture::span(),
            }
        }

        fn template() -> TypedLeaf {
            let template = RustTemplate {
                template: Rc::from(Self::TEMPLATE),
                type_expr: TypeExpr::new(
                    TypeExprKind::Primitive(PrimitiveType::I64),
                    PassingFixture::span(),
                ),
                clauses: Vec::new(),
                lent: None,
                native: None,
                origin: TextOrigin::Written,
            };
            TypedLeaf::Rust(Rc::new(template).into())
        }

        fn written_view_after_call_to(&mut self, leaf: TypedLeaf) -> TypedArgument {
            let mut callee = self.holding_callee(leaf);
            let mut arguments = [TypedArgument {
                value: self.passing.local(Self::view()),
                borrow: Borrow::Shared,
            }];
            (self.passing.view_argument_borrows()).write_borrows(&mut callee, &mut arguments);
            let [argument] = arguments;
            argument
        }
    }

    #[test]
    fn a_held_view_passed_to_a_closure_takes_a_written_borrow() {
        let mut fixture = ViewBorrowFixture::new();
        let local = TypedLeaf::Local(fixture.passing.binding("main"));
        let argument = fixture.written_view_after_call_to(local);
        assert!(matches!(argument.value.kind, TypedExprKind::Borrow(..)));
        assert_eq!(argument.borrow, Borrow::None);
    }

    #[test]
    fn a_held_view_passed_to_a_template_stays_as_written() {
        let mut fixture = ViewBorrowFixture::new();
        let argument = fixture.written_view_after_call_to(ViewBorrowFixture::template());
        assert!(matches!(argument.value.kind, TypedExprKind::Leaf(_)));
        assert_eq!(argument.borrow, Borrow::Shared);
    }
}
