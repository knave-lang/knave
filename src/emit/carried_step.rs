use super::carried_fields::CarriedFields;
use super::followed_call::FollowedCall;
use super::function_flows::FunctionFlows;
use super::path_step::PathStep;
use crate::core::FieldLabel;
use crate::ownership::{CarriedIterators, CarriedType};
use crate::types::{LentPlaces, Type, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

#[derive(Clone, Copy)]
pub struct CarriedStep<'r, 'p> {
    known: FunctionFlows<'r, 'p>,
}

impl<'r, 'p> CarriedStep<'r, 'p> {
    pub fn new(known: FunctionFlows<'r, 'p>) -> Self {
        Self { known }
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
        if self.known.rules().held_borrows().may_hold(ty) {
            carried
        } else {
            CarriedType::Free
        }
    }

    fn fields(self) -> CarriedFields<'p> {
        CarriedFields::new(self.known.rules().program())
    }

    fn read(
        self,
        (owner, label): (&TypedExpr, &FieldLabel),
        read_type: &Type,
        carried: CarriedType,
    ) -> Option<CarriedType> {
        let lends_the_field = LentPlaces::new(self.known.rules().program()).lends_field(
            &owner.ty,
            &label.name,
            read_type,
        );
        let lends_the_whole_owner = lends_the_field
            && (carried.is_free()
                || owner.ty.is_reference()
                || (self.known.rules().held_borrows())
                    .drop_may_read(&owner.ty, CarriedIterators::of(&carried).drop()));
        let field = self.fields().read(owner, label, carried)?;
        Some(if lends_the_whole_owner {
            field.borrowed()
        } else {
            field
        })
    }

    fn call(
        self,
        parent: &TypedExpr,
        child: &TypedExpr,
        carried: CarriedType,
    ) -> Option<CarriedType> {
        let step = PathStep::first_of(&[parent, child]);
        let call = step.outer_call()?;
        if TypedLambda::inlinable_literal(call.callee).is_some() {
            return Some(carried);
        }
        let followed = FollowedCall::new(self.known, call);
        Some(match step.passed_argument() {
            Some((_, position)) => followed.result_of(position, carried),
            None => followed.result_of_callee(),
        })
    }
}
