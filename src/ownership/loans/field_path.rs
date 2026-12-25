use std::iter;

use super::loan_place::LoanPlace;
use super::stored_parts::StoredParts;
use crate::core::ReferenceKind;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct FieldPath {
    crossed: Vec<ReferenceKind>,
    copies_its_value: bool,
    borrows_a_view: bool,
}

impl FieldPath {
    pub fn of(field: &TypedExpr, stored: &StoredParts<'_>) -> Self {
        let part = Self::part_read_by(field, stored);
        let copies_a_reference = matches!(part, Some(Type::Ref(..)));
        Self {
            crossed: Self::crossed_by_the_owner_of(field, stored),
            copies_its_value: !field.ty.is_reference() || copies_a_reference,
            borrows_a_view: part.is_some_and(|part| part.is_held_as_view()),
        }
    }

    pub fn copies_its_value(&self) -> bool {
        self.copies_its_value
    }

    pub fn borrows_a_view(&self) -> bool {
        self.borrows_a_view
    }

    pub fn crosses_a_reference(&self) -> bool {
        !self.crossed.is_empty()
    }

    pub fn layers_left_by_a_copy(&self) -> usize {
        self.crossed.len()
    }

    pub fn layers_left_by_a_borrow(&self) -> usize {
        self.crossed
            .iter()
            .rposition(|kind| *kind == ReferenceKind::Shared)
            .unwrap_or_default()
    }

    fn crossed_by_the_owner_of(field: &TypedExpr, stored: &StoredParts<'_>) -> Vec<ReferenceKind> {
        let TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) = &field.kind else {
            return Vec::new();
        };
        let mut crossed = Self::crossed_by_the_owner_of(owner, stored);
        if LoanPlace::is_a_field_read(owner) {
            let part = Self::part_read_by(owner, stored);
            let reference = part.filter(|part| matches!(part, Type::Ref(..)));
            crossed.extend(reference.iter().flat_map(Self::references_around));
        } else {
            crossed.extend(Self::references_around(&owner.ty));
        }
        crossed
    }

    fn part_read_by(read: &TypedExpr, stored: &StoredParts<'_>) -> Option<Type> {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                stored.part(&owner.ty, label)
            }
            _ => None,
        }
    }

    fn references_around(ty: &Type) -> impl Iterator<Item = ReferenceKind> + '_ {
        iter::successors(Some(ty), |ty| Some(ty.referent())).map_while(|ty| match ty {
            Type::Ref(..) => Some(ReferenceKind::Shared),
            Type::Mut(..) => Some(ReferenceKind::Mutable),
            _ => None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::FieldPath;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::stored_parts::StoredParts;

    #[test]
    fn a_field_read_through_a_mutable_reference_crosses_it() {
        let source = LambdaSource::new(
            "(use kernel new struct)
            (struct boxed (value int))
            (defn main ()
              (local owner (new boxed (value 1)))
              (local borrow (mut owner))
              (local part (:value borrow))
              (println part))",
        );
        let types = source.program().declarations.types();
        let path = FieldPath::of(source.bound("part"), &StoredParts::new(types));
        assert!(path.crosses_a_reference());
    }

    #[test]
    fn a_field_that_stores_a_reference_crosses_that_reference_alone() {
        let source = LambdaSource::new(
            "(defstruct (shelf t) :items t)
            (defn main ()
              (local lent (:items (:items (->shelf :items (ref (->shelf :items (vec 1)))))))
              (println (len lent)))",
        );
        let types = source.program().declarations.types();
        let path = FieldPath::of(source.bound("lent"), &StoredParts::new(types));
        assert!(path.crosses_a_reference());
        assert_eq!(path.layers_left_by_a_borrow(), 0);
    }

    #[test]
    fn a_field_that_stores_a_mutable_reference_crosses_nothing() {
        let source = LambdaSource::new(
            "(use kernel new struct)
            (struct boxed (value int))
            (struct (holder 'a) (owner (mut 'a boxed)))
            (defn main ()
              (local owner (new boxed (value 1)))
              (local held (new holder (owner (mut owner))))
              (local part (:value (:owner held)))
              (println part))",
        );
        let types = source.program().declarations.types();
        let path = FieldPath::of(source.bound("part"), &StoredParts::new(types));
        assert!(!path.crosses_a_reference());
    }
}
