use super::changed_holdings::ChangedHoldings;
use super::crossed_layers::CrossedLayers;
use super::field_path::FieldPath;
use super::field_references::FieldReferences;
use super::holdings::Holdings;
use super::layer_changes::LayerChanges;
use super::read_from::ReadFrom;
use super::stored_parts::StoredParts;
use crate::types::{TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct FieldReads<'c, 'w> {
    changes: &'c mut LayerChanges<'w>,
}

impl<'c, 'w> FieldReads<'c, 'w> {
    pub fn new(changes: &'c mut LayerChanges<'w>) -> Self {
        Self { changes }
    }

    pub fn path(&self, field: &TypedExpr) -> FieldPath {
        let structs = self.program().declarations.types().structs();
        FieldPath::of(field, &StoredParts::new(structs))
    }

    pub fn copied(&mut self, field: &TypedExpr, root: Holdings) -> Holdings {
        let left = self.path(field).layers_left_by_a_copy();
        CrossedLayers::from(left).dropped_from(self.along(field, root))
    }

    pub fn borrowed(&mut self, field: &TypedExpr, root: Holdings) -> Holdings {
        let path = self.path(field);
        let held = self.along(field, root);
        if path.crosses_a_reference() {
            CrossedLayers::from(path.layers_left_by_a_borrow()).dropped_from(held)
        } else {
            held.within()
        }
    }

    fn program(&self) -> &'w TypedProgram {
        self.changes.shapes().program()
    }

    fn along(&mut self, path: &TypedExpr, root: Holdings) -> Holdings {
        match &path.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => {
                let read = self.along(owner, root);
                self.read(path, read)
            }
            _ => root,
        }
    }

    fn read(&mut self, field: &TypedExpr, owner: Holdings) -> Holdings {
        let references = FieldReferences::new(self.program());
        match references.part_read_by(field) {
            Some(part) => {
                let change = ReadFrom {
                    part,
                    absent_references: references.absent_from(field),
                };
                ChangedHoldings::new(owner, self.changes).by(change)
            }
            None => owner,
        }
    }
}
