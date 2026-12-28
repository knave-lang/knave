use super::carried_fields::CarriedFields;
use super::followed_call::FollowedCall;
use super::function_flows::FunctionFlows;
use super::place_reads::PlaceReads;
use crate::core::FieldLabel;
use crate::emit::path_step::PathStep;
use crate::ownership::{CarriedIterators, CarriedType};
use crate::types::owners::WrittenBorrow;
use crate::types::{Type, TypedExpr, TypedExprKind, TypedLambda, TypedStructExpr};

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
                self.read(parent, (owner, label), carried)
            }
            _ => self.call(parent, child, carried),
        }
    }

    fn borrowed_from(self, place: &TypedExpr, carried: CarriedType) -> CarriedType {
        if !carried.is_free() && self.reads().read_a_place(place) {
            carried
        } else {
            carried.borrowed()
        }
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
        read: &TypedExpr,
        (owner, label): (&TypedExpr, &FieldLabel),
        carried: CarriedType,
    ) -> Option<CarriedType> {
        let (owner, carried) = self.read_from(owner, carried);
        let lends_the_field = self.lends_the_field(read);
        let lends_the_whole_owner = lends_the_field && self.may_lend_whole(&owner.ty, &carried);
        let field = self.fields().read(owner, label, carried)?;
        let lends_a_held_part = lends_the_field && !field.is_free();
        Some(if lends_the_whole_owner || lends_a_held_part {
            field.borrowed()
        } else {
            field
        })
    }

    fn read_from(self, owner: &TypedExpr, carried: CarriedType) -> (&TypedExpr, CarriedType) {
        match WrittenBorrow::of(owner).map(WrittenBorrow::value) {
            Some(item) if self.reads().read_an_item(item) => (item, carried),
            Some(field) if PlaceUse::is_a_field(field) => (field, carried.dereferenced()),
            Some(value) => self.read_from(value, carried.dereferenced()),
            None if self.lends_the_field(owner) => (owner, carried.dereferenced()),
            None => (owner, carried),
        }
    }

    fn lends_the_field(self, read: &TypedExpr) -> bool {
        self.place_use.lends(read) || self.reads().lend_a_field(read)
    }

    fn reads(self) -> PlaceReads<'r, 'p> {
        PlaceReads::new(self.known.rules())
    }

    fn may_lend_whole(self, owner: &Type, carried: &CarriedType) -> bool {
        carried.is_free()
            || matches!(carried, CarriedType::Reference(_))
            || (self.known.rules().held_borrows())
                .drop_may_read(owner, CarriedIterators::of(carried).drop())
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
