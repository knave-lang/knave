mod cast_search;
mod expectation;
mod expected_places;
mod found_casts;
mod type_cast;

pub(super) use type_cast::TypeCast;

use std::cell::OnceCell;
use std::ptr;

use super::item_kind::ItemKind;
use super::plan::EmitPlan;
use super::shared_functions::{ExpressionAddress, SharedAnnotations};
use crate::types::{
    PassedCall, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};
use cast_search::CastSearch;
use expectation::Expectation;
use expected_places::ExpectedPlaces;
use found_casts::FoundCasts;

pub(super) struct FunctionCasts<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    definition: &'a TypedDefinition,
    casts: OnceCell<FoundCasts>,
    lone_functions: Vec<Option<ExpressionAddress>>,
}

impl<'a> FunctionCasts<'a> {
    pub(super) fn of(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedDefinition,
    ) -> Self {
        Self {
            program,
            plan,
            definition,
            casts: OnceCell::new(),
            lone_functions: Vec::new(),
        }
    }

    pub(super) fn type_of(&self, function: &TypedExpr) -> Option<Type> {
        let is_cast = Self::is_function(function)
            && !self.is_alone_in_its_call(function)
            && self.casts().contain(function);
        is_cast.then(|| SharedAnnotations::new(self.program).annotation_of(&function.ty))
    }

    fn is_alone_in_its_call(&self, function: &TypedExpr) -> bool {
        self.lone_functions.last() == Some(&Some(ExpressionAddress::of(function)))
    }

    pub(super) fn enter_call(&mut self, value: &TypedExpr, call: &PassedCall) {
        let lone_function = Self::lone_function(value, call);
        self.lone_functions
            .push(lone_function.map(ExpressionAddress::of));
    }

    fn lone_function<'e>(value: &TypedExpr, call: &PassedCall<'e>) -> Option<&'e TypedExpr> {
        let mut arguments = call.arguments.iter().map(|argument| &argument.value);
        let function = arguments
            .clone()
            .find(|argument| Self::is_function(argument))?;
        let joins_functions = value.ty.holds_function()
            || arguments.any(|other| !ptr::eq(other, function) && other.ty.holds_function());
        (!joins_functions).then_some(function)
    }

    pub(super) fn leave_call(&mut self) {
        self.lone_functions.pop();
    }

    fn is_function(value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Function(..))
            && matches!(
                value.kind,
                TypedExprKind::Fn(_) | TypedExprKind::Leaf(TypedLeaf::Global(..))
            )
    }

    fn casts(&self) -> &FoundCasts {
        self.casts.get_or_init(|| {
            CastSearch::new(self.program, self.plan, &self.definition.value)
                .casts(&self.definition.value, &self.expected_places())
        })
    }

    fn expected_places(&self) -> ExpectedPlaces {
        let item = self.plan.item(self.definition.binding);
        match item.map(|item| item.kind) {
            Some(ItemKind::Function) => ExpectedPlaces::of_opaque_result(&self.definition.value.ty),
            _ => ExpectedPlaces::from(Expectation::Fixed),
        }
    }
}
