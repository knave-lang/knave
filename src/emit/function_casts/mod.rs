mod bound_arguments;
mod cast_search;
mod enclosing_statements;
mod expectation;
mod expected_places;
mod found_casts;
mod function_cast;

pub(super) use function_cast::FunctionCast;

use std::cell::OnceCell;

use super::item_kind::ItemKind;
use super::plan::EmitPlan;
use super::shared_functions::SharedAnnotations;
use super::struct_functions::StructFunctions;
use super::written_values::ExpressionAddress;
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
    struct_functions: StructFunctions,
    casts: OnceCell<FoundCasts>,
    uncast_arguments: Vec<Option<ExpressionAddress>>,
}

impl<'a> FunctionCasts<'a> {
    pub(super) fn of(
        (program, plan): (&'a TypedProgram, &'a EmitPlan<'a>),
        definition: &'a TypedDefinition,
        struct_functions: StructFunctions,
    ) -> Self {
        Self {
            program,
            plan,
            definition,
            struct_functions,
            casts: OnceCell::new(),
            uncast_arguments: Vec::new(),
        }
    }

    pub(super) fn of_function(&self, function: &TypedExpr) -> Option<FunctionCast> {
        if self.struct_functions.need_type_at(function) {
            return Some(FunctionCast::in_a_shared_field(function));
        }
        let is_cast = Self::is_function(function)
            && !self.is_known_uncast(function)
            && self.casts().contain(function);
        let annotations = SharedAnnotations::new(self.program);
        is_cast.then(|| FunctionCast::to(annotations.annotation_of(&function.ty)))
    }

    fn is_known_uncast(&self, function: &TypedExpr) -> bool {
        self.uncast_arguments.last() == Some(&Some(ExpressionAddress::of(function)))
    }

    pub(super) fn skip_cast_search_in(&mut self, value: &TypedExpr, call: &PassedCall) {
        let argument_known_uncast = Self::argument_known_uncast(value, call);
        self.uncast_arguments
            .push(argument_known_uncast.map(ExpressionAddress::of));
    }

    fn argument_known_uncast<'e>(
        value: &TypedExpr,
        call: &PassedCall<'e>,
    ) -> Option<&'e TypedExpr> {
        if value.ty.holds_function() {
            return None;
        }
        let mut arguments = call.arguments.iter().map(|argument| &argument.value);
        arguments.find(|argument| Self::is_function(argument))
    }

    pub(super) fn resume_cast_search(&mut self) {
        self.uncast_arguments.pop();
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
