use rustc_hash::FxHashSet;

use super::lent_parameter::Lender;
use super::lent_parameters::LentParameters;
use super::parameter_place::ParameterPlace;
use crate::core::{BindingId, ReferenceKind};
use crate::types::{Type, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub struct MutablePlaces<'s> {
    parameters: &'s LentParameters<'s>,
    followed: FxHashSet<ParameterPlace>,
}

impl<'s> MutablePlaces<'s> {
    pub fn new(parameters: &'s LentParameters<'s>) -> Self {
        Self {
            parameters,
            followed: FxHashSet::default(),
        }
    }

    pub fn reach(mut self, lender: &Lender) -> bool {
        let Some(place) = self.parameters.place(lender.parameter) else {
            return false;
        };
        (lender.takers.iter()).all(|taker| self.takes_only(*taker, lender.parameter))
            && !self.parameters.reaches_an_inferred_parameter(place)
            && self.are_given_to(place)
    }

    fn takes_only(&self, taker: ParameterPlace, parameter: BindingId) -> bool {
        (self.parameters.calls_of(taker.function).iter())
            .all(|arguments| Self::changeable_root(arguments, taker.position) == Some(parameter))
    }

    fn are_given_to(&mut self, parameter: ParameterPlace) -> bool {
        if !self.followed.insert(parameter) {
            return true;
        }
        let calls = self.parameters.calls_of(parameter.function);
        (calls.iter()).all(|arguments| self.is_given(arguments, parameter.position))
    }

    fn is_given(&mut self, arguments: &[TypedArgument], position: usize) -> bool {
        let Some(root) = Self::changeable_root(arguments, position) else {
            return false;
        };
        (self.parameters.place(root)).is_none_or(|passed_on| self.are_given_to(passed_on))
    }

    fn changeable_root(arguments: &[TypedArgument], position: usize) -> Option<BindingId> {
        let root = Self::changeable(&arguments.get(position)?.value)?;
        let is_passed_twice = (arguments.iter().enumerate())
            .filter(|(other, _)| *other != position)
            .any(|(_, argument)| Self::root(&argument.value) == Some(root));
        (!is_passed_twice).then_some(root)
    }

    fn changeable(value: &TypedExpr) -> Option<BindingId> {
        let is_shared = matches!(value.ty, Type::Ref(..));
        Self::root(value).filter(|_| !is_shared)
    }

    fn root(value: &TypedExpr) -> Option<BindingId> {
        match &value.kind {
            TypedExprKind::Borrow(ReferenceKind::Mutable, place) => Self::root(place),
            TypedExprKind::Leaf(TypedLeaf::Local(local)) => Some(*local),
            _ => value.field_place().map(|place| place.root),
        }
    }
}
