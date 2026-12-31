use super::view_coercion::ViewCoercion;
use crate::core::{PrimitiveType, ReferenceKind};
use crate::types::ty::Type;
use crate::types::typed::{PlaceTypes, TypedArgument, TypedExpr, TypedExprKind};
use crate::types::unification::Unifier;

pub(in crate::types) struct StringViews<'a> {
    unifier: &'a Unifier,
    places: PlaceTypes<'a>,
}

impl<'a> StringViews<'a> {
    pub(in crate::types) fn new(unifier: &'a Unifier, places: PlaceTypes<'a>) -> Self {
        Self { unifier, places }
    }

    pub(in crate::types) fn strings_to_view_beside_views(
        &self,
        positions: impl Iterator<Item = usize> + Clone,
        arguments: &[TypedArgument],
    ) -> Option<Vec<usize>> {
        if !positions
            .clone()
            .any(|position| self.is_string_view(&arguments[position].value.ty))
        {
            return None;
        }
        Some(
            positions
                .filter(|&position| self.borrows_string_as_written(&arguments[position].value))
                .collect(),
        )
    }

    fn is_string_view(&self, value: &Type) -> bool {
        match self.unifier.resolve(value) {
            Type::Ref(_, view) => ViewCoercion::new(&view, &Self::owned_string()).views_string(),
            _ => false,
        }
    }

    fn borrows_string_as_written(&self, value: &TypedExpr) -> bool {
        let TypedExprKind::Borrow(ReferenceKind::Shared, place) = &value.kind else {
            return false;
        };
        let borrowed = self.places.read(place);
        self.unifier.resolve(&borrowed) == Self::owned_string()
    }

    fn owned_string() -> Type {
        Type::Primitive(PrimitiveType::String)
    }

    pub(in crate::types) fn closure_result_needs_view(&self, result: &Type, found: &Type) -> bool {
        match (self.unifier.resolve(result), self.unifier.resolve(found)) {
            (Type::Ref(_, view), Type::Ref(_, owned)) => {
                ViewCoercion::new(&view, &owned).views_string()
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::types::Type;
    use crate::types::passing::PassingFixture;

    #[test]
    fn a_closure_returning_a_borrowed_string_as_a_view_is_viewed() {
        let fixture = PassingFixture::new();
        let result = Type::shared(PassingFixture::str());
        let found = Type::shared(PassingFixture::string());
        assert!(
            fixture
                .string_views()
                .closure_result_needs_view(&result, &found)
        );
    }

    #[test]
    fn a_closure_returning_a_view_is_not_viewed_again() {
        let fixture = PassingFixture::new();
        let result = Type::shared(PassingFixture::str());
        assert!(
            !fixture
                .string_views()
                .closure_result_needs_view(&result, &result)
        );
    }

    #[test]
    fn a_closure_returning_a_value_is_not_viewed() {
        let fixture = PassingFixture::new();
        let (result, found) = (PassingFixture::str(), PassingFixture::string());
        assert!(
            !fixture
                .string_views()
                .closure_result_needs_view(&result, &found)
        );
    }

    #[test]
    fn a_written_string_borrow_beside_a_view_is_viewed() {
        let fixture = PassingFixture::new();
        let arguments = [
            fixture.argument(fixture.written_borrow(PassingFixture::string())),
            fixture.argument(fixture.local(Type::shared(PassingFixture::str()))),
        ];
        let viewed = fixture
            .string_views()
            .strings_to_view_beside_views(0..2, &arguments);
        assert_eq!(viewed, Some(vec![0]));
    }

    #[test]
    fn string_borrows_with_no_view_beside_them_are_not_viewed() {
        let fixture = PassingFixture::new();
        let arguments = [
            fixture.argument(fixture.written_borrow(PassingFixture::string())),
            fixture.argument(fixture.written_borrow(PassingFixture::string())),
        ];
        let viewed = fixture
            .string_views()
            .strings_to_view_beside_views(0..2, &arguments);
        assert!(viewed.is_none());
    }

    #[test]
    fn only_shared_borrows_of_strings_beside_a_view_are_viewed() {
        let fixture = PassingFixture::new();
        let arguments = [
            fixture.argument(fixture.local(Type::shared(PassingFixture::str()))),
            fixture.argument(fixture.written_mut_borrow(PassingFixture::string())),
            fixture.argument(fixture.written_borrow(PassingFixture::int())),
        ];
        let viewed = fixture
            .string_views()
            .strings_to_view_beside_views(0..3, &arguments);
        assert_eq!(viewed, Some(Vec::new()));
    }
}
