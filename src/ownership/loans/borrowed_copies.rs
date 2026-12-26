use rustc_hash::FxHashSet;

use super::holdings::Holdings;
use super::stored_parts::StoredParts;
use crate::core::BindingId;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram, TypedStructExpr};

#[derive(Clone)]
pub struct BorrowedCopies<'w> {
    stored: StoredParts<'w>,
    names: FxHashSet<BindingId>,
}

impl<'w> BorrowedCopies<'w> {
    pub fn bind(&mut self, binding: BindingId, value: &TypedExpr) {
        if self.include(value) {
            self.names.insert(binding);
        }
    }

    pub fn dereferenced(&self, reference: &TypedExpr, held: Holdings) -> Holdings {
        if self.include(reference) {
            held
        } else {
            held.referent()
        }
    }

    fn include(&self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => self.names.contains(binding),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                let part = self.stored.part(&owner.ty, label);
                part.filter(|part| matches!(part, Type::Ref(..)))
                    .is_some_and(|part| part.reference_depth() < value.ty.reference_depth())
            }
            _ => false,
        }
    }
}

impl<'w> From<&'w TypedProgram> for BorrowedCopies<'w> {
    fn from(program: &'w TypedProgram) -> Self {
        Self {
            stored: StoredParts::new(program.declarations.types()),
            names: FxHashSet::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::BorrowedCopies;
    use crate::core::BindingId;
    use crate::ownership::lambda_source::LambdaSource;

    #[test]
    fn a_read_of_a_stored_reference_and_its_name_are_borrowed_copies() {
        let source = LambdaSource::new(
            "(defstruct (shelf t) :items t)
            (defn main ()
              (local items (vec 1))
              (local stored (:items (->shelf :items (ref items))))
              (local owned (:items (->shelf :items 1)))
              (println 1))",
        );
        let mut copies = BorrowedCopies::from(source.program());
        assert!(copies.include(source.bound("stored")));
        assert!(!copies.include(source.bound("owned")));
        assert!(!copies.include(source.bound("items")));
        copies.bind(BindingId::from_index(0), source.bound("items"));
        assert!(copies.names.is_empty());
        copies.bind(BindingId::from_index(0), source.bound("stored"));
        assert_eq!(copies.names.len(), 1);
    }

    #[test]
    fn a_reference_read_with_its_stored_type_is_no_borrowed_copy() {
        let source = LambdaSource::new(
            "(use kernel new struct)
            (struct boxed (value int))
            (struct (holder 'a) (owner (ref 'a boxed)))
            (defn main ()
              (local owner (new boxed (value 1)))
              (local held (new holder (owner (ref owner))))
              (local read (:owner held))
              (println 1))",
        );
        assert_eq!(source.bound("read").ty.reference_depth(), 1);
        assert!(!BorrowedCopies::from(source.program()).include(source.bound("read")));
    }
}
