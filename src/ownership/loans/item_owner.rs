use super::item_source::ItemSource;
use super::loan_place::LoanPlace;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemOwner {
    Temporary,
    UnnamedField,
    Place,
    Reference,
}

impl ItemOwner {
    pub fn of(collection: &TypedExpr) -> Self {
        match LoanPlace::of(collection) {
            None => Self::of_no_place(collection),
            Some(_) if collection.ty.is_reference() => Self::Reference,
            Some(_) => Self::Place,
        }
    }

    pub fn of_borrowed(borrowed: &TypedExpr) -> Self {
        let is_a_field_of_a_name =
            LoanPlace::is_a_field_read(borrowed) && LoanPlace::of(borrowed).is_some();
        match Self::of(borrowed) {
            Self::Reference if is_a_field_of_a_name => Self::Place,
            owner => owner,
        }
    }

    pub fn when_borrowed(self) -> ItemSource {
        match self {
            Self::Temporary => ItemSource::BorrowedTemporary,
            Self::UnnamedField => ItemSource::UnnamedField,
            Self::Place => ItemSource::BorrowedPlace,
            Self::Reference => ItemSource::Unknown,
        }
    }

    pub fn when_read(self) -> ItemSource {
        match self {
            Self::Temporary | Self::UnnamedField => ItemSource::Unknown,
            Self::Place => ItemSource::NamedCollection,
            Self::Reference => ItemSource::NamedReference,
        }
    }

    fn of_no_place(collection: &TypedExpr) -> Self {
        match &collection.kind {
            TypedExprKind::Borrow(_, borrowed) => Self::of_borrowed(borrowed),
            TypedExprKind::Deref(_) => Self::Reference,
            TypedExprKind::Struct(TypedStructExpr::Field(..)) => {
                let root = LoanPlace::owner_at_the_root(collection);
                match Self::of(root) {
                    Self::Temporary if !root.ty.is_reference() => Self::UnnamedField,
                    owner => owner,
                }
            }
            _ => Self::Temporary,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ItemOwner, ItemSource};
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn only_a_place_gives_its_name_to_the_items_of_a_borrowed_temporary() {
        let read = |owner: ItemOwner| ItemSource::BorrowedTemporary.then(owner.when_read());
        assert!(read(ItemOwner::Place).is_named());
        assert!(!read(ItemOwner::Reference).is_named());
    }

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
              (local borrowed-field (ref (:items lent)))
              (local double (ref lent))
              (local read (deref double))
              (local unnamed (:items (ref owned)))
              (local moved owned)
              (local unnamed-field (:items (->shelf :items (vec 1))))
              (local borrowed-unnamed (:items (ref (->shelf :items (vec 1)))))
              (local through-a-borrow (ref (:items (ref lent))))
              (println 1))",
        );
        let owner = |name| ItemOwner::of(source.bound(name));
        assert_eq!(owner("owned"), ItemOwner::Temporary);
        assert_eq!(owner("temporary"), ItemOwner::Temporary);
        assert_eq!(owner("lent"), ItemOwner::Place);
        assert_eq!(owner("moved"), ItemOwner::Place);
        assert_eq!(owner("alias"), ItemOwner::Reference);
        assert_eq!(owner("field"), ItemOwner::Reference);
        assert_eq!(owner("borrowed-field"), ItemOwner::Place);
        assert_eq!(owner("double"), ItemOwner::Reference);
        assert_eq!(owner("read"), ItemOwner::Reference);
        assert_eq!(owner("unnamed"), ItemOwner::Place);
        assert_eq!(owner("unnamed-field"), ItemOwner::UnnamedField);
        assert_eq!(owner("borrowed-unnamed"), ItemOwner::Temporary);
        assert_eq!(owner("through-a-borrow"), ItemOwner::Reference);
    }
}
