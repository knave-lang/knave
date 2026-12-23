use super::place_types::PlaceTypes;
use super::ty::{Lifetime, Type};
use super::typed::TypedExpr;
use super::unifier::Unifier;

pub(super) struct CallLoans<'a> {
    places: PlaceTypes<'a>,
    unifier: &'a Unifier,
}

impl<'a> CallLoans<'a> {
    pub(super) fn new(places: PlaceTypes<'a>, unifier: &'a Unifier) -> Self {
        Self { places, unifier }
    }

    pub(super) fn lend(referent: Type) -> Type {
        Type::Ref(Lifetime::LentByCall, Box::new(referent))
    }

    pub(super) fn lent(ty: &Type) -> bool {
        matches!(ty, Type::Ref(Lifetime::LentByCall, _))
    }

    pub(super) fn may_lend(&self, value: &TypedExpr) -> bool {
        let written = self.unifier.resolve(&self.places.read(value));
        Self::lent(&written) || (PlaceTypes::reads_a_field(value) && !written.is_reference())
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::CallLoans;
    use crate::core::{Literal, PrimitiveType};
    use crate::source::{SourceId, Span};
    use crate::types::declarations::{DeclaredTypes, TypeDeclarations};
    use crate::types::place_types::PlaceTypes;
    use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};
    use crate::types::unifier::Unifier;
    use crate::types::{Type, TypedSource};

    struct LoanFixture {
        types: TypeDeclarations,
        unifier: Unifier,
    }

    impl LoanFixture {
        fn new() -> Self {
            let mut program = TypedSource::expand("(defn main () (println 1))").typed();
            Self {
                types: program.declarations.take_types(),
                unifier: Unifier::default(),
            }
        }

        fn may_lend(&self, ty: Type) -> bool {
            let places = PlaceTypes::new(&self.unifier, DeclaredTypes::new(&self.types));
            CallLoans::new(places, &self.unifier).may_lend(&TypedExpr {
                kind: TypedExprKind::Leaf(TypedLeaf::Literal(Literal::Bool(true))),
                ty,
                span: Span::new(SourceId::new(0), 0..0),
            })
        }

        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }
    }

    #[test]
    fn a_loan_of_a_call_equals_a_written_borrow() {
        let lent = CallLoans::lend(LoanFixture::number());
        let written = Type::shared(LoanFixture::number());
        assert_eq!(lent, written);
        assert_eq!(FxHashSet::from_iter([lent, written]).len(), 1);
    }

    #[test]
    fn only_a_type_that_a_call_lent_is_lent() {
        assert!(CallLoans::lent(&CallLoans::lend(LoanFixture::number())));
        assert!(!CallLoans::lent(&Type::shared(LoanFixture::number())));
        assert!(!CallLoans::lent(&LoanFixture::number()));
    }

    #[test]
    fn a_value_that_reads_no_field_lends_only_what_a_call_lent() {
        let fixture = LoanFixture::new();
        assert!(fixture.may_lend(CallLoans::lend(LoanFixture::number())));
        assert!(!fixture.may_lend(Type::shared(LoanFixture::number())));
        assert!(!fixture.may_lend(LoanFixture::number()));
    }
}
