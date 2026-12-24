use super::item_source::ItemSource;
use super::loan_place::LoanPlace;
use crate::types::{TypedExpr, TypedExprKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemOwner {
    Temporary,
    Place,
    Reference,
}

impl ItemOwner {
    pub fn of(collection: &TypedExpr) -> Self {
        match LoanPlace::of(collection) {
            None => Self::of_no_place(collection),
            Some(_) if Self::is_behind_a_reference(collection) => Self::Reference,
            Some(_) => Self::Place,
        }
    }

    pub fn when_borrowed(self) -> ItemSource {
        match self {
            Self::Temporary => ItemSource::BorrowedTemporary,
            Self::Place => ItemSource::BorrowedPlace,
            Self::Reference => ItemSource::Unknown,
        }
    }

    pub fn when_read(self) -> ItemSource {
        match self {
            Self::Temporary => ItemSource::Unknown,
            Self::Place => ItemSource::NamedCollection,
            Self::Reference => ItemSource::NamedReference,
        }
    }

    fn of_no_place(collection: &TypedExpr) -> Self {
        match &collection.kind {
            TypedExprKind::Borrow(_, borrowed) => Self::of(borrowed),
            _ => Self::Temporary,
        }
    }

    fn is_behind_a_reference(place: &TypedExpr) -> bool {
        place.ty.is_reference() || LoanPlace::owner_at_the_root(place).ty.is_reference()
    }
}

#[cfg(test)]
mod tests {
    use super::ItemOwner;
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn a_collection_belongs_to_a_place_a_reference_or_a_temporary() {
        let source = LambdaSource::new(
            "(defstruct shelf :items (vec int))

            (defn main ()
              (local owned (->shelf :items (vec 1)))
              (local lent (ref owned))
              (local temporary (ref (vec 1)))
              (local alias lent)
              (local field (:items owned))
              (local moved owned)
              (println 1))",
        );
        let owner = |name| ItemOwner::of(source.bound(name));
        assert_eq!(owner("owned"), ItemOwner::Temporary);
        assert_eq!(owner("temporary"), ItemOwner::Temporary);
        assert_eq!(owner("lent"), ItemOwner::Place);
        assert_eq!(owner("moved"), ItemOwner::Place);
        assert_eq!(owner("alias"), ItemOwner::Reference);
        assert_eq!(owner("field"), ItemOwner::Reference);
    }
}
