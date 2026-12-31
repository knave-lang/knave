use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::argument_adoption::ArgumentAdoption;
use super::bound_search::BoundSearch;
use super::examined_bounds::ExaminedBounds;
use crate::source::Span;
use crate::types::declarations::Declarations;
use crate::types::obligations::Implementor;
use crate::types::traits::TraitArguments;
use crate::types::ty::{Bound, GenericId, GenericParam, Type, TypeVar};
use crate::types::unification::{TypeVariables, Unifier};

pub(in crate::types) struct MeetableBounds<'c> {
    declarations: &'c Declarations,
    unifier: Unifier,
    examined: ExaminedBounds,
    span: Span,
}

impl<'c> MeetableBounds<'c> {
    pub(in crate::types) fn new(declarations: &'c Declarations, span: Span) -> Self {
        let unifier = Unifier::from(Rc::clone(declarations.traits().table.projections()));
        Self {
            declarations,
            unifier,
            examined: ExaminedBounds::default(),
            span,
        }
    }

    pub(in crate::types) fn opened(
        &mut self,
        params: &[GenericParam],
    ) -> FxHashMap<GenericId, Type> {
        params
            .iter()
            .map(|param| (param.id, self.unifier.fresh()))
            .collect()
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
            && wanted.is_none_or(|wanted| self.adopts(&row_argument, bound, wanted))
            && self.requirements_may_be_met(row, &row_parameters)
    }

    fn adopts(&mut self, argument: &Type, bound: &Bound, wanted: Type) -> bool {
        let wanted = Bound {
            argument: Some(wanted),
            ..bound.clone()
        };
        let traits = self.traits();
        ArgumentAdoption::new(&mut self.unifier, traits)
            .adopt(&wanted, argument, self.span)
            .is_ok()
    }

    fn wanted_argument(&self, bound: &Bound, implementor: &Type) -> Option<Type> {
        match &bound.argument {
            Some(argument) => Some(argument.clone()),
            None if TraitArguments::of(self.traits()).fixes(bound.binding) => None,
            None => Some(implementor.clone()),
        }
    }

    fn renamed(&mut self, wanted: Option<Type>, implementor: &Type) -> (Option<Type>, Type) {
        let fresh: FxHashMap<TypeVar, Type> = TypeVariables::new(&self.unifier)
            .free_in_each(wanted.iter().chain([implementor]))
            .into_iter()
            .map(|var| (var, self.unifier.fresh()))
            .collect();
        (
            wanted.map(|wanted| wanted.substitute_vars(&fresh)),
            implementor.substitute_vars(&fresh),
        )
    }

    fn requirements_may_be_met(
        &mut self,
        row: &Implementor,
        row_parameters: &FxHashMap<GenericId, Type>,
    ) -> bool {
        row.scheme.params.iter().all(|param| {
            let implementor = self.unifier.resolve(&row_parameters[&param.id]);
            param.bounds.iter().all(|bound| {
                let required = self
                    .unifier
                    .resolve_bound(&bound.substituted(row_parameters));
                self.may_meet(&required, &implementor)
            })
        })
    }

    fn unifies(&mut self, expected: &Type, found: &Type) -> bool {
        self.unifier.unify(expected, found, self.span).is_ok()
    }
}

impl<'c> BoundSearch<'c> for MeetableBounds<'c> {
    fn declarations(&self) -> &'c Declarations {
        self.declarations
    }

    fn unifier(&mut self) -> &mut Unifier {
        &mut self.unifier
    }

    fn examined(&mut self) -> &mut ExaminedBounds {
        &mut self.examined
    }

    fn rows_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        self.traits()
            .rows(bound.binding)
            .candidate_rows(implementor)
            .any(|row| self.row_may_meet(row, bound, implementor))
    }
}
