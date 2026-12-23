use std::rc::Rc;

use super::part_links::PartLinks;
use super::slot_links::SlotLinks;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedProgram, TypedStructExpr};

pub struct FieldReads<'p> {
    program: &'p TypedProgram,
    parts: PartLinks<'p>,
}

impl<'p> FieldReads<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            parts: PartLinks::new(program),
        }
    }

    pub fn parts(&self) -> &PartLinks<'p> {
        &self.parts
    }

    pub fn reads_through_a_stored_reference(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.stores_reference(&owner.ty, &label.name)
                    || self.reads_through_a_stored_reference(owner)
            }
            _ => read.ty.is_reference(),
        }
    }

    pub fn borrows_its_field(&self, read: &TypedExpr) -> bool {
        match &read.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                read.ty.is_reference() && !self.stores_reference(&owner.ty, &label.name)
            }
            _ => false,
        }
    }

    pub fn stored_references(&self, place: &TypedExpr) -> usize {
        Self::references_of(&place.ty) - usize::from(self.borrows_its_field(place))
    }

    pub fn field_links(&self, owner: &Type, field: &str) -> Rc<SlotLinks> {
        match self.program.declarations.types().structs().behind(owner) {
            Some(found) => self.parts.field_links(found.binding, field),
            None => Rc::new(SlotLinks::everywhere()),
        }
    }

    fn references_of(ty: &Type) -> usize {
        match ty {
            Type::Ref(_, referent) | Type::Mut(_, referent) => 1 + Self::references_of(referent),
            _ => 0,
        }
    }

    fn stores_reference(&self, owner: &Type, field: &str) -> bool {
        self.program
            .declarations
            .types()
            .structs()
            .behind(owner)
            .is_some_and(|found| found.definition.holds_reference_in(field, found.arguments))
    }
}
