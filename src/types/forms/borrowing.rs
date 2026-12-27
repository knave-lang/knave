use super::{ChangeNotes, ChildTyping, ExpressionForm, PlaceReads};
use crate::core::{Expr, ReferenceKind};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::expectation::Expectation;
use crate::types::problems::MutBorrowProblems;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind};

pub(in crate::types) struct Borrowing<'e> {
    kind: ReferenceKind,
    value: &'e Expr,
    span: Span,
}

impl<'e> Borrowing<'e> {
    pub(in crate::types) fn new(kind: ReferenceKind, value: &'e Expr, span: Span) -> Self {
        Self { kind, value, span }
    }
}

impl<C> ExpressionForm<C> for Borrowing<'_>
where
    C: ChangeNotes + ChildTyping + PlaceReads,
{
    fn type_against(
        &self,
        context: &mut C,
        _hint: Option<Expectation>,
    ) -> Result<TypedExpr, Diagnostic> {
        let value = context.type_child(self.value)?;
        if self.kind == ReferenceKind::Mutable && !value.is_place() {
            return Err(MutBorrowProblems::mut_borrow_of_copy(
                value.span,
                context.field_place(&value),
            ));
        }
        let ty = match self.kind {
            ReferenceKind::Shared => Type::shared(context.read_type(&value)),
            ReferenceKind::Mutable => {
                context.note_mutable_borrow();
                Type::mutable(context.changed_type(&value))
            }
        };
        Ok(TypedExpr {
            kind: TypedExprKind::Borrow(self.kind, Box::new(value)),
            ty,
            span: self.span,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::Borrowing;
    use crate::core::{BindingId, Expr, ExprKind, Leaf, Literal, PrimitiveType, ReferenceKind};
    use crate::diagnostic::Diagnostic;
    use crate::types::forms::form_fixtures::FormFixtures;
    use crate::types::forms::{ChangeNotes, ChildTyping, ExpressionForm, PlaceReads};
    use crate::types::ty::Type;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

    #[derive(Default)]
    struct BorrowingFixture {
        noted_borrows: usize,
    }

    impl BorrowingFixture {
        fn borrow(&mut self, kind: ReferenceKind, value: &Expr) -> Result<TypedExpr, Diagnostic> {
            Borrowing::new(kind, value, FormFixtures::span()).type_against(self, None)
        }

        fn local() -> Expr {
            Expr::new(
                ExprKind::Leaf(Leaf::Var(BindingId::from_index(0))),
                FormFixtures::span(),
            )
        }

        fn value() -> Expr {
            FormFixtures::leaf(Literal::String(Rc::from("x")))
        }

        fn read_type() -> Type {
            Type::Primitive(PrimitiveType::Str)
        }

        fn changed_type() -> Type {
            Type::Primitive(PrimitiveType::String)
        }
    }

    impl ChildTyping for BorrowingFixture {
        fn type_child(&mut self, child: &Expr) -> Result<TypedExpr, Diagnostic> {
            let kind = match child.kind() {
                ExprKind::Leaf(Leaf::Var(binding)) => TypedLeaf::Local(*binding),
                ExprKind::Leaf(Leaf::Literal(literal)) => TypedLeaf::Literal(literal.clone()),
                _ => panic!("the fixture types leaves only"),
            };
            Ok(TypedExpr {
                kind: TypedExprKind::Leaf(kind),
                ty: Self::read_type(),
                span: child.span(),
            })
        }
    }

    impl ChangeNotes for BorrowingFixture {
        fn note_mutable_borrow(&mut self) {
            self.noted_borrows += 1;
        }

        fn note_call(&mut self, _callee: &TypedExpr) {
            unreachable!("the fixture calls nothing")
        }
    }

    impl PlaceReads for BorrowingFixture {
        fn read_type(&self, _value: &TypedExpr) -> Type {
            Self::read_type()
        }

        fn changed_type(&self, _value: &TypedExpr) -> Type {
            Self::changed_type()
        }

        fn field_place(&self, _value: &TypedExpr) -> Option<String> {
            None
        }
    }

    #[test]
    fn a_mut_borrow_of_a_value_is_refused() {
        let borrowed =
            BorrowingFixture::default().borrow(ReferenceKind::Mutable, &BorrowingFixture::value());
        assert!(borrowed.is_err());
    }

    #[test]
    fn a_shared_borrow_of_a_value_reads_its_type() {
        let borrowed =
            BorrowingFixture::default().borrow(ReferenceKind::Shared, &BorrowingFixture::value());
        let ty = borrowed.map(|typed| typed.ty).ok();
        assert_eq!(ty, Some(Type::shared(BorrowingFixture::read_type())));
    }

    #[test]
    fn a_mut_borrow_of_a_place_takes_its_changed_type() {
        let borrowed =
            BorrowingFixture::default().borrow(ReferenceKind::Mutable, &BorrowingFixture::local());
        let ty = borrowed.map(|typed| typed.ty).ok();
        assert_eq!(ty, Some(Type::mutable(BorrowingFixture::changed_type())));
    }

    #[test]
    fn only_a_mut_borrow_is_noted_as_a_change() {
        let mut fixture = BorrowingFixture::default();
        let local = BorrowingFixture::local();
        (fixture.borrow(ReferenceKind::Shared, &local)).expect("a place lends");
        assert_eq!(fixture.noted_borrows, 0);
        (fixture.borrow(ReferenceKind::Mutable, &local)).expect("a place lends");
        assert_eq!(fixture.noted_borrows, 1);
    }
}
