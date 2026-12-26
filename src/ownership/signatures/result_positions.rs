use super::method_lifetimes::MethodLifetimes;
use super::method_signature::MethodSignature;
use super::shared_lifetimes::SharedLifetimes;
use crate::types::{ResultRegions, Type, TypePosition, TypedDefinition, TypedLambda, TypedProgram};

pub struct ResultPositions<'a> {
    program: &'a TypedProgram,
}

impl<'a> ResultPositions<'a> {
    pub fn new(program: &'a TypedProgram) -> Self {
        Self { program }
    }

    pub fn of_function(
        &self,
        definition: &TypedDefinition,
        lambda: &TypedLambda,
        parameters: &[Type],
    ) -> TypePosition {
        let lending = ResultRegions::of(&self.program.ownership.regions, lambda);
        let lends_a_borrow = (lending.lending_positions().into_iter())
            .filter_map(|position| parameters.get(position))
            .any(|parameter| self.program.type_holds_borrow(parameter));
        if lends_a_borrow || self.lifetimes().is_named_by_function(definition, lambda) {
            TypePosition::Signature
        } else {
            TypePosition::StaticResult
        }
    }

    pub fn of_method(
        &self,
        method: &MethodSignature<'_>,
        lifetimes: &MethodLifetimes,
        parameters: &[Type],
    ) -> TypePosition {
        let takes_a_borrow =
            (parameters.iter()).any(|parameter| self.program.type_holds_borrow(parameter));
        if takes_a_borrow || self.lifetimes().is_named_by_method(method, lifetimes) {
            TypePosition::Signature
        } else {
            TypePosition::StaticResult
        }
    }

    fn lifetimes(&self) -> SharedLifetimes<'a> {
        SharedLifetimes::new(self.program)
    }
}
