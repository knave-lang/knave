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
        } else if matches!(field.kind, TypedExprKind::Leaf(_)) {
            held.within()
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
