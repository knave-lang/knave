use super::passing_tables::PassingTables;
use super::shared_call::SharedCall;
use crate::core::CloneTrait;
use crate::types::call_loans::CallLoans;
use crate::types::group_depths::GroupDepths;
use crate::types::place_types::PlaceTypes;
use crate::types::ty::Bound;
use crate::types::typed::{TypedArgument, TypedExpr};
use crate::types::unifier::Unifier;
use crate::types::written_argument::WrittenArgument;

pub(super) struct SharedArgumentDepths<'a> {
    call: SharedCall<'a>,
    tables: PassingTables<'a>,
    unifier: &'a Unifier,
}

impl<'a> SharedArgumentDepths<'a> {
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

    pub(super) fn of(&self, arguments: &[TypedArgument]) -> GroupDepths {
        let reads_places = self.reads_a_field_of(arguments) && self.reads_places();
        let loans = CallLoans::new(self.places(), self.unifier);
        let written = (self.call.group.positions()).map(|position| {
            let value = &arguments[position].value;
            WrittenArgument {
                position,
                resolved: self.unifier.resolve(&value.ty),
                depth: if reads_places {
                    self.place_depth(value)
                } else {
                    self.value_depth(value)
                },
                lent_by_call: loans.may_lend(value),
            }
        });
        GroupDepths::new(written.collect())
    }

    fn reads_a_field_of(&self, arguments: &[TypedArgument]) -> bool {
        (self.call.group.positions())
            .any(|position| PlaceTypes::reads_a_field(&arguments[position].value))
    }

    fn reads_places(&self) -> bool {
        self.reads_a_place() || self.clones_places()
    }

    fn reads_a_place(&self) -> bool {
        (self.call.group.positions()).any(|position| self.call.callee.reads_place_at(position))
    }

    fn place_depth(&self, value: &TypedExpr) -> usize {
        self.places().reference_depth_as_written(value)
    }

    fn value_depth(&self, value: &TypedExpr) -> usize {
        self.places().reference_depth_as_passed(value)
    }

    fn clones_places(&self) -> bool {
        self.may_clone() && self.requires_clone()
    }

    fn may_clone(&self) -> bool {
        self.call.callee.is_template() || self.infers_a_parameter()
    }

    fn infers_a_parameter(&self) -> bool {
        let written = &self.tables.collected.checking_facts.written_parameters;
        self.call.callee.function().is_some_and(|function| {
            (self.call.group.positions()).any(|position| !written.written_at(function, position))
        })
    }

    fn requires_clone(&self) -> bool {
        (self.call.group.members().iter())
            .flat_map(|member| self.unifier.bounds(member.var))
            .any(|bound| self.is_clone(bound))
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
