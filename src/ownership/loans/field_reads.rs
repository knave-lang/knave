use super::changed_holdings::ChangedHoldings;
use super::crossed_layers::CrossedLayers;
use super::field_path::FieldPath;
use super::field_references::FieldReferences;
use super::holdings::Holdings;
use super::item_owner::ItemOwner;
use super::items_from::ItemsFrom;
use super::layer_changes::LayerChanges;
use super::matched_value::MatchedValue;
use super::read_from::ReadFrom;
use super::stored_parts::StoredParts;
use super::unplaced_loans::UnplacedLoans;
use crate::types::{TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct FieldReads<'c, 'w> {
    changes: &'c mut LayerChanges<'w>,
}

impl<'c, 'w> FieldReads<'c, 'w> {
    pub fn new(changes: &'c mut LayerChanges<'w>) -> Self {
        Self { changes }
    }

    pub fn path(&self, field: &TypedExpr) -> FieldPath {
        FieldPath::of(field, &self.stored_parts())
    }

    pub fn copied(&mut self, field: &TypedExpr, root: Holdings) -> Holdings {
        if root == Holdings::default() {
            return root;
        }
        let left = self.path(field).layers_left_by_a_copy();
        CrossedLayers::from(left).dropped_from(self.along(field, root))
    }

    pub fn borrowed(&mut self, field: &TypedExpr, root: Holdings) -> Holdings {
        if root == Holdings::default() {
            return root;
        }
        let path = self.path(field);
        let held = self.along(field, root);
        if path.crosses_a_reference() {
            CrossedLayers::from(path.layers_left_by_a_borrow()).dropped_from(held)
        } else {
            let source = self.owner(field).when_borrowed();
            ChangedHoldings::new(held.within(), self.changes).by(ItemsFrom { source })
        }
    }

    pub fn owner(&self, borrowed: &TypedExpr) -> ItemOwner {
        if self.stored_parts().give_a_shared_reference_to(borrowed) {
            ItemOwner::Reference
        } else {
            ItemOwner::of_borrowed(borrowed)
        }
    }

    fn stored_parts(&self) -> StoredParts<'w> {
        StoredParts::new(self.program().declarations.types())
    }

    fn program(&self) -> &'w TypedProgram {
        self.changes.shapes().program()
    }

    fn along(&mut self, path: &TypedExpr, root: Holdings) -> Holdings {
        match &path.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                let read = self.along(owner, root);
                self.read(
                    path,
                    MatchedValue {
                        ty: &owner.ty,
                        held: &read,
                    },
                )
            }
            _ => root,
        }
    }

    fn read(&mut self, field: &TypedExpr, owner: MatchedValue<'_>) -> Holdings {
        if owner.holds_nothing() {
            return Holdings::default();
        }
        let references = FieldReferences::new(self.program());
        match references.part_read_by(field) {
            Some(part) => {
                let change = ReadFrom {
                    part,
                    absent_references: references.absent_from(field),
                    unplaced: UnplacedLoans::new(self.program()).reach_a_part_of(owner.ty),
                };
                ChangedHoldings::new(owner.held.clone(), self.changes).by(change)
            }
            None => owner.held.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::FieldReads;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::item_owner::ItemOwner;
    use crate::ownership::loans::layer_changes::LayerChanges;
    use crate::ownership::loans::loan_shapes::LoanShapes;

    #[test]
    fn only_a_field_that_stores_a_reference_belongs_to_a_reference() {
        let source = LambdaSource::new(
            "(defstruct (shelf t) :items t)

            (defn main ()
              (local texts (vec 1))
              (local owning (->shelf :items (vec 1)))
              (local lending (->shelf :items (ref texts)))
              (local owned (:items owning))
              (local lent (:items lending))
              (local unnamed (:items (->shelf :items (ref texts))))
              (println 1))",
        );
        let shapes = LoanShapes::new(source.program());
        let mut changes = LayerChanges::new(&shapes);
        let reads = FieldReads::new(&mut changes);
        let owner = |name| reads.owner(source.bound(name));
        assert_eq!(owner("lent"), ItemOwner::Reference);
        assert_eq!(owner("unnamed"), ItemOwner::Reference);
        assert_eq!(owner("owned"), ItemOwner::Place);
    }
}
