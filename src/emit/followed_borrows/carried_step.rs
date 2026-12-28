use super::carried_fields::CarriedFields;
use super::followed_call::FollowedCall;
use super::function_flows::FunctionFlows;
use crate::core::FieldLabel;
use crate::emit::called_templates::CalledTemplates;
use crate::emit::path_step::PathStep;
use crate::ownership::{CarriedIterators, CarriedType};
use crate::types::{LentPlaces, Type, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

mod place_use;

pub use place_use::PlaceUse;

#[derive(Clone, Copy)]
pub struct CarriedStep<'r, 'p> {
    known: FunctionFlows<'r, 'p>,
    place_use: PlaceUse,
}

impl<'r, 'p> CarriedStep<'r, 'p> {
    pub fn new(known: FunctionFlows<'r, 'p>, place_use: PlaceUse) -> Self {
        Self { known, place_use }
    }

    pub fn into_parent(
        self,
        parent: &TypedExpr,
        child: &TypedExpr,
        carried: CarriedType,
    ) -> CarriedType {
        let carried = (self.step(parent, child, carried)).unwrap_or(CarriedType::Whole);
        if self.place_use.lends(parent) {
            carried
        } else {
            self.held_by(&parent.ty, carried)
        }
    }

    fn step(
        self,
        parent: &TypedExpr,
        child: &TypedExpr,
        carried: CarriedType,
    ) -> Option<CarriedType> {
        match &parent.kind {
            TypedExprKind::Control(_) | TypedExprKind::Infer(_) | TypedExprKind::Fn(_) => {
                Some(carried)
            }
            TypedExprKind::Borrow(_, place) => Some(self.borrowed_from(place, carried)),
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
        }
    }

    fn borrowed_from(self, place: &TypedExpr, carried: CarriedType) -> CarriedType {
        if !carried.is_free() && (self.reads_an_item(place) || PlaceUse::is_a_field(place)) {
            carried
        } else {
            carried.borrowed()
        }
    }

    fn read_behind_a_borrow(self, place: &TypedExpr, carried: CarriedType) -> CarriedType {
        if self.reads_an_item(place) {
            carried
        } else {
            carried.dereferenced()
        }
    }

    fn reads_an_item(self, place: &TypedExpr) -> bool {
        let rules = self.known.rules();
        CalledTemplates::new(rules.program(), rules.plan()).read_an_item(place)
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
        if let TypedExprKind::Borrow(_, place) = &owner.kind {
            let carried = self.read_behind_a_borrow(place, carried);
            return self.read((place, label), read_type, carried);
        }
        let carried = self.read_from(owner, carried);
        let lends_the_whole_owner = (self.place_use == PlaceUse::Borrowed
            || self.lends((owner, label), read_type))
            && self.may_lend_whole(&owner.ty, &carried);
        let field = self.fields().read(owner, label, carried)?;
        let lends_a_held_part =
            !field.is_free() && self.adds_a_reference((owner, label), read_type);
        Some(if lends_the_whole_owner || lends_a_held_part {
            field.borrowed()
        } else {
            field
        })
    }

    fn read_from(self, owner: &TypedExpr, carried: CarriedType) -> CarriedType {
        if self.reads_a_place(owner) {
            carried.dereferenced()
        } else {
            carried
        }
    }

    fn may_lend_whole(self, owner: &Type, carried: &CarriedType) -> bool {
        carried.is_free()
            || matches!(carried, CarriedType::Reference(_))
            || (self.known.rules().held_borrows())
                .drop_may_read(owner, CarriedIterators::of(carried).drop())
    }

    fn lends(self, (owner, label): (&TypedExpr, &FieldLabel), read_type: &Type) -> bool {
        LentPlaces::new(self.known.rules().program()).lends_field(&owner.ty, &label.name, read_type)
    }

    fn reads_a_place(self, value: &TypedExpr) -> bool {
        match &value.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                self.adds_a_reference((owner, label), &value.ty)
            }
            _ => false,
        }
    }

    fn adds_a_reference(self, (owner, label): (&TypedExpr, &FieldLabel), read_type: &Type) -> bool {
        let declared =
            LentPlaces::new(self.known.rules().program()).declared_field(&owner.ty, &label.name);
        self.place_use == PlaceUse::Borrowed
            || declared
                .is_some_and(|declared| declared.reference_depth() < read_type.reference_depth())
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
