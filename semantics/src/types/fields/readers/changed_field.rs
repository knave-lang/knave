use crate::core::{FieldLabel, ReferenceKind};
use crate::types::passing::PassedCall;
use crate::types::ty::{GenericId, Type, Unborrowed};
use crate::types::typed::{Borrow, TypedArgument, TypedExpr, TypedExprKind, TypedStructExpr};

pub(in crate::types::fields) struct ChangedField<'e> {
    owner: &'e TypedExpr,
    pub(in crate::types::fields) label: &'e FieldLabel,
}

impl<'e> ChangedField<'e> {
    pub(in crate::types::fields) fn all_changed_by(expr: &'e TypedExpr) -> Vec<Self> {
        let places = Self::places_changed_by(expr).into_iter();
        places.flat_map(Self::all_on_the_way_to).collect()
    }

    pub(in crate::types::fields) fn owner_parameter(&self) -> Option<GenericId> {
        match Unborrowed::of(&self.owner.ty) {
            Type::Generic(parameter) => Some(*parameter),
            _ => None,
        }
    }

    fn places_changed_by(expr: &'e TypedExpr) -> Vec<&'e TypedExpr> {
        match &expr.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => vec![place],
            _ => PassedCall::of(expr).map_or_else(Vec::new, Self::places_passed_to_change),
        }
    }

    fn places_passed_to_change(call: PassedCall<'e>) -> Vec<&'e TypedExpr> {
        let parameters = match &call.callee.ty {
            Type::Function(_, parameters, _) => parameters.as_slice(),
            _ => &[],
        };
        let is_changed = |position: usize, argument: &TypedArgument| {
            argument.borrow == Borrow::Mutable
                || matches!(parameters.get(position), Some(Type::Mut(..)))
        };
        (call.arguments.iter().enumerate())
            .filter(|(position, argument)| is_changed(*position, argument))
            .map(|(_, argument)| &argument.value)
            .collect()
    }

    fn all_on_the_way_to(place: &'e TypedExpr) -> impl Iterator<Item = Self> {
        std::iter::successors(Self::read_by(place), |outer| Self::read_by(outer.owner))
    }

    fn read_by(place: &'e TypedExpr) -> Option<Self> {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, label)) => {
                Some(Self { owner, label })
            }
            _ => None,
        }
    }
}
