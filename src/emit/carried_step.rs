use super::carried_fields::CarriedFields;
use super::owner_rules::OwnerRules;
use super::path_step::PathStep;
use crate::core::FieldLabel;
use crate::ownership::CarriedType;
use crate::types::{
    Borrow, LentPlaces, PassedCall, Type, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr,
};

#[derive(Clone, Copy)]
pub struct CarriedStep<'r, 'p> {
    rules: &'r OwnerRules<'p>,
}

impl<'r, 'p> CarriedStep<'r, 'p> {
    pub fn new(rules: &'r OwnerRules<'p>) -> Self {
        Self { rules }
    }

    pub fn into_parent(
        self,
        parent: &TypedExpr,
        child: &TypedExpr,
        carried: CarriedType,
    ) -> CarriedType {
        let step = match &parent.kind {
            TypedExprKind::Control(_) | TypedExprKind::Infer(_) => Some(carried),
            TypedExprKind::Borrow(..) => Some(carried.borrowed()),
            TypedExprKind::Deref(_) => Some(carried.dereferenced()),
            TypedExprKind::Variant(variant, values, order) => {
                self.fields()
                    .built_variant((*variant, values, order), child, &carried)
            }
            TypedExprKind::Struct(TypedStructExpr::New(owner, fields)) => self
                .fields()
                .built_struct((*owner, fields), child, &carried),
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.read((owner, label), &parent.ty, carried)
            }
            _ => self.call(parent, child, carried),
        };
        self.held_by(&parent.ty, step.unwrap_or(CarriedType::Whole))
    }

    fn held_by(self, ty: &Type, carried: CarriedType) -> CarriedType {
        if self.rules.held_borrows().may_hold(ty) {
            carried
        } else {
            CarriedType::Free
        }
    }

    fn fields(self) -> CarriedFields<'p> {
        CarriedFields::new(self.rules.program())
    }

    fn read(
        self,
        (owner, label): (&TypedExpr, &FieldLabel),
        read_type: &Type,
        carried: CarriedType,
    ) -> Option<CarriedType> {
        let lends_the_field =
            LentPlaces::new(self.rules.program()).lends_field(&owner.ty, &label.name, read_type);
        let lends_the_whole_owner = lends_the_field
            && (carried.is_free()
                || owner.ty.is_reference()
                || self.rules.held_borrows().drop_may_read(&owner.ty));
        let field = self.fields().read(owner, label, carried)?;
        Some(
            if lends_the_whole_owner || lends_the_field && !field.is_free() {
                field.borrowed()
            } else {
                field
            },
        )
    }

    fn call(
        self,
        parent: &TypedExpr,
        child: &TypedExpr,
        carried: CarriedType,
    ) -> Option<CarriedType> {
        if TypedLambda::inlinable_literal(PassedCall::of(parent)?.callee).is_some() {
            return Some(carried);
        }
        let (call, position) = PathStep::first_of(&[parent, child]).passed_argument()?;
        let signature = self.rules.signatures().of(call.callee)?;
        let passed = Self::passed(call.arguments[position].borrow, carried);
        Some(signature.result_of(position, &passed))
    }

    pub fn passed(borrow: Borrow, carried: CarriedType) -> CarriedType {
        match borrow {
            Borrow::Shared | Borrow::Mutable => carried.borrowed(),
            Borrow::Deref(_) | Borrow::Collapse(_) if !carried.is_free() => CarriedType::Whole,
            _ => carried,
        }
    }
}
