use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::declarations::Declarations;
use super::examined_bounds::ExaminedBounds;
use super::fields::FieldReadSelection;
use super::obligations::Implementor;
use super::traits::TraitTable;
use super::ty::{Bound, GenericId, GenericParam, Type, TypeVar};
use super::type_variables::TypeVariables;
use super::unifier::Unifier;
use crate::source::Span;

pub(super) struct MeetableBounds<'c> {
    declarations: &'c Declarations,
    unifier: Unifier,
    examined: ExaminedBounds,
    span: Span,
}

impl<'c> MeetableBounds<'c> {
    pub(super) fn new(declarations: &'c Declarations, span: Span) -> Self {
        let mut unifier = Unifier::default();
        unifier.adopt_projections(Rc::clone(declarations.traits().table.projections()));
        Self {
            declarations,
            unifier,
            examined: ExaminedBounds::default(),
            span,
        }
    }

    pub(super) fn opened(&mut self, params: &[GenericParam]) -> FxHashMap<GenericId, Type> {
        params
            .iter()
            .map(|param| (param.id, self.unifier.fresh()))
            .collect()
    }

    pub(super) fn may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        let traits = self.traits();
        let owner = FieldReadSelection::owner(traits, bound, implementor);
        if matches!(owner, Type::Var(_)) || self.is_met_by_a_boxed_object(bound, owner) {
            return true;
        }
        let normalized = traits.projections().normalize_deep(owner);
        let (examined, implementor) = self.canonical(bound, &normalized);
        if self.examined.repeats(&examined, &implementor) {
            return false;
        }
        if self.examined.is_at_its_maximum_depth() {
            return true;
        }
        self.examined.enter(examined, implementor);
        let met = self.a_row_may_meet(bound, &normalized);
        self.examined.leave();
        met
    }

    fn canonical(&self, bound: &Bound, implementor: &Type) -> (Bound, Type) {
        let numbered: FxHashMap<TypeVar, Type> = self
            .open_variables(bound.argument.as_ref(), implementor)
            .into_iter()
            .enumerate()
            .map(|(position, var)| (var, Type::Var(TypeVar::new(position))))
            .collect();
        (
            bound.substituted_vars(&numbered),
            implementor.substitute_vars(&numbered),
        )
    }

    fn a_row_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        self.traits()
            .rows(bound.binding)
            .candidate_rows(implementor)
            .any(|row| self.row_may_meet(row, bound, implementor))
    }

    fn row_may_meet(&mut self, row: &Implementor, bound: &Bound, implementor: &Type) -> bool {
        let (wanted, implementor) =
            self.renamed(self.wanted_argument(bound, implementor), implementor);
        let row_parameters = self.opened(&row.scheme.params);
        let row_body = row.scheme.body.substitute(&row_parameters);
        let row_argument = row.argument.as_ref().map_or_else(
            || row_body.clone(),
            |argument| argument.substitute(&row_parameters),
        );
        self.unifies(&row_body, &implementor)
            && wanted.is_none_or(|wanted| self.unifies(&row_argument, &wanted))
            && self.requirements_may_be_met(row, &row_parameters)
    }

    fn wanted_argument(&self, bound: &Bound, implementor: &Type) -> Option<Type> {
        let associated = self
            .traits()
            .get(bound.binding)
            .is_some_and(|known| known.associated.is_some());
        match &bound.argument {
            Some(argument) => Some(argument.clone()),
            None if associated => None,
            None => Some(implementor.clone()),
        }
    }

    fn renamed(&mut self, wanted: Option<Type>, implementor: &Type) -> (Option<Type>, Type) {
        let fresh: FxHashMap<TypeVar, Type> = self
            .open_variables(wanted.as_ref(), implementor)
            .into_iter()
            .map(|var| (var, self.unifier.fresh()))
            .collect();
        (
            wanted.map(|wanted| wanted.substitute_vars(&fresh)),
            implementor.substitute_vars(&fresh),
        )
    }

    fn open_variables(&self, argument: Option<&Type>, implementor: &Type) -> Vec<TypeVar> {
        let variables = TypeVariables::new(&self.unifier);
        let mut open = variables.free_in(implementor);
        open.extend(
            argument
                .into_iter()
                .flat_map(|argument| variables.free_in(argument)),
        );
        open
    }

    fn requirements_may_be_met(
        &mut self,
        row: &Implementor,
        row_parameters: &FxHashMap<GenericId, Type>,
    ) -> bool {
        row.scheme.params.iter().all(|param| {
            let implementor = self.unifier.resolve(&row_parameters[&param.id]);
            param.bounds.iter().all(|bound| {
                let required = self.resolved(&bound.substituted(row_parameters));
                self.may_meet(&required, &implementor)
            })
        })
    }

    fn resolved(&self, bound: &Bound) -> Bound {
        Bound {
            argument: bound
                .argument
                .as_ref()
                .map(|argument| self.unifier.resolve(argument)),
            ..bound.clone()
        }
    }

    fn unifies(&mut self, expected: &Type, found: &Type) -> bool {
        self.unifier.unify(expected, found, self.span).is_ok()
    }

    fn is_met_by_a_boxed_object(&self, bound: &Bound, implementor: &Type) -> bool {
        let inclusions = self.traits().inclusions();
        self.declarations
            .types()
            .boxed_object(implementor)
            .is_some_and(|object| inclusions.is_met_by(bound.binding, object))
    }

    fn traits(&self) -> &'c TraitTable {
        &self.declarations.traits().table
    }
}
