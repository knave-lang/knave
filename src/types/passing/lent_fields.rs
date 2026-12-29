use super::passing_tables::PassingTables;
use super::shared_call::SharedCall;
use crate::core::CloneTrait;
use crate::types::place_types::PlaceTypes;
use crate::types::ty::{Bound, Type};
use crate::types::typed::{TypedArgument, TypedExpr};
use crate::types::unifier::Unifier;

pub(super) struct LentFields<'a> {
    call: SharedCall<'a>,
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> LentFields<'a> {
    pub(super) fn new(
        call: SharedCall<'a>,
        tables: PassingTables<'a>,
        unifier: &'a Unifier,
    ) -> Self {
        Self {
            call,
            tables,
            unifier,
        }
    }

    pub(super) fn fill(&self, arguments: &[TypedArgument]) -> bool {
        self.every_argument_is_a_borrowed_field(arguments)
            && self.the_result_may_hold_an_argument()
            && !self.the_callee_may_clone()
    }

    fn every_argument_is_a_borrowed_field(&self, arguments: &[TypedArgument]) -> bool {
        (self.call.group.positions()).all(|at| self.is_borrowed_field(&arguments[at].value))
    }

    fn is_borrowed_field(&self, value: &TypedExpr) -> bool {
        PlaceTypes::reads_a_field(value)
            && value.is_place()
            && self.unifier.resolve(&value.ty).reference_depth() == 1
            && self.places().reference_depth_as_written(value) == 0
    }

    fn the_result_may_hold_an_argument(&self) -> bool {
        self.call.callee.result().is_some_and(|result| {
            let result = self.unifier.resolve(result);
            (self.call.group.members().iter())
                .any(|member| result.contains(&self.unifier.shallow(&Type::Var(member.var))))
        })
    }

    fn the_callee_may_clone(&self) -> bool {
        self.infers_a_parameter()
            && (self.call.group.members().iter())
                .flat_map(|member| self.unifier.bounds(member.var))
                .any(|bound| self.is_clone(bound))
    }

    fn infers_a_parameter(&self) -> bool {
        let written = &self.tables.collected.checking_facts.written_parameters;
        self.call.callee.function().is_some_and(|function| {
            (self.call.group.positions()).any(|position| !written.written_at(function, position))
        })
    }

    fn is_clone(&self, bound: &Bound) -> bool {
        (self.tables.declarations.traits().table)
            .get(bound.binding)
            .is_some_and(|required| &*required.path == CloneTrait::PATH)
    }

    fn places(&self) -> PlaceTypes<'a> {
        PlaceTypes::new(self.unifier, self.tables.declared_types())
    }
}
