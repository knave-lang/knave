use super::added_reference::AddedReference;
use crate::core::{BindingId, FieldLabel};
use crate::ownership::part_types::PartTypes;
use crate::types::{Type, TypeDeclarations, TypedExpr, TypedExprKind, TypedStructExpr};

pub struct StoredParts<'r> {
    types: &'r TypeDeclarations,
}

impl<'r> StoredParts<'r> {
    pub fn new(types: &'r TypeDeclarations) -> Self {
        Self { types }
    }

    pub fn are_borrowed_by(&self, read: &TypedExpr) -> bool {
        matches!(
            &read.kind,
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label))
                if read.ty.is_reference() && !self.are_shared_in(&owner.ty, label)
        )
    }

    pub fn are_references_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        self.stored_part(owner, label)
            .is_some_and(|part| part.is_reference())
    }

    pub fn reference_added_by(&self, read: &Type, stored: (&Type, &FieldLabel)) -> AddedReference {
        if !read.is_reference() {
            return AddedReference::None;
        }
        match self.stored_part(stored.0, stored.1) {
            Some(part)
                if part.is_reference()
                    && !(Self::is_shallower(part, read)
                        && self.instantiated_are_shallower(read, stored)) =>
            {
                AddedReference::None
            }
            Some(Type::Ref(..)) => AddedReference::ToACopy,
            _ => AddedReference::ToTheField,
        }
    }

    fn instantiated_are_shallower(
        &self,
        read: &Type,
        (owner, label): (&Type, &FieldLabel),
    ) -> bool {
        PartTypes::new(self.types)
            .at(Self::behind_references(owner), label)
            .is_some_and(|part| Self::is_shallower(&part, read))
    }

    fn is_shallower(part: &Type, read: &Type) -> bool {
        part.depth_of_references_and_muts() < read.depth_of_references_and_muts()
    }

    pub fn are_shared_in(&self, owner: &Type, label: &FieldLabel) -> bool {
        matches!(self.stored_part(owner, label), Some(Type::Ref(..)))
    }

    pub fn struct_behind(&self, owner: &Type) -> Option<BindingId> {
        self.types
            .structs()
            .behind(owner)
            .map(|found| found.binding)
    }

    pub fn behind_references(ty: &Type) -> &Type {
        match ty {
            Type::Ref(_, inner) | Type::Mut(_, inner) => Self::behind_references(inner),
            _ => ty,
        }
    }

    fn stored_part<'t>(&'t self, owner: &'t Type, label: &FieldLabel) -> Option<&'t Type> {
        PartTypes::new(self.types).declared_at(Self::behind_references(owner), label)
    }
}
