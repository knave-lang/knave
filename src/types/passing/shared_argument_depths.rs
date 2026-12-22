use super::passing_tables::PassingTables;
use super::shared_call::SharedCall;
use crate::core::CloneTrait;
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
        let clones_places = self.clones_places();
        let written = (self.call.group.positions()).map(|position| {
            let value = &arguments[position].value;
            let reads_place = clones_places || self.call.callee.borrows_at(position);
            WrittenArgument {
                position,
                resolved: self.unifier.resolve(&value.ty),
                depth: if reads_place {
                    self.place_depth(value)
                } else {
                    self.value_depth(value)
                },
            }
        });
        GroupDepths::new(written.collect())
    }

    fn place_depth(&self, value: &TypedExpr) -> usize {
        self.places().reference_depth_as_written(value)
    }

    fn value_depth(&self, value: &TypedExpr) -> usize {
        self.places().reference_depth_as_passed(value)
    }

    fn clones_places(&self) -> bool {
        self.infers_a_parameter() && self.requires_clone()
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
