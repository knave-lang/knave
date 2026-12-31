use rustc_hash::FxHashMap;

use super::boxed_object_bounds::BoxedObjectBounds;
use super::examined_bounds::ExaminedBounds;
use crate::types::declarations::Declarations;
use crate::types::fields::FieldReadSelection;
use crate::types::traits::TraitTable;
use crate::types::ty::{Bound, Type, TypeVar};
use crate::types::unification::{TypeVariables, Unifier};

pub(in crate::types) trait BoundSearch<'c> {
    fn declarations(&self) -> &'c Declarations;

    fn unifier(&mut self) -> &mut Unifier;

    fn examined(&mut self) -> &mut ExaminedBounds;

    fn rows_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool;

    fn may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        let owner = FieldReadSelection::owner(self.traits(), bound, implementor);
        if matches!(owner, Type::Var(_))
            || BoxedObjectBounds::of(self.declarations()).meets(owner, bound)
        {
            return true;
        }
        let normalized = self.traits().projections().normalize_deep(owner);
        let (examined, implementor) = self.canonical(bound, &normalized);
        if self.examined().repeats(&examined, &implementor) {
            return false;
        }
        if self.examined().reaches_a_limit() {
            return true;
        }
        self.examined().enter(examined, implementor);
        let met = self.rows_may_meet(bound, &normalized);
        self.examined().leave();
        met
    }

    fn canonical(&mut self, bound: &Bound, implementor: &Type) -> (Bound, Type) {
        let numbered: FxHashMap<TypeVar, Type> = TypeVariables::new(self.unifier())
            .free_in_order(bound.argument.iter().chain([implementor]))
            .enumerate()
            .map(|(position, var)| (var, Type::Var(TypeVar::new(position))))
            .collect();
        (
            bound.substituted_vars(&numbered),
            implementor.substitute_vars(&numbered),
        )
    }

    fn traits(&self) -> &'c TraitTable {
        &self.declarations().traits().table
    }
}
