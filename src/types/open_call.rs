use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::bound_search::BoundSearch;
use super::declarations::Declarations;
use super::examined_bounds::ExaminedBounds;
use super::obligations::Selection;
use super::row_settlement::RowSettlement;
use super::ty::{Bound, GenericId, GenericParam, Scheme, Type};
use super::unifier::Unifier;
use crate::source::Span;

pub(super) struct OpenCall<'c> {
    declarations: &'c Declarations,
    unifier: Unifier,
    examined: ExaminedBounds,
    solved: FxHashMap<GenericId, Type>,
    span: Span,
}

impl<'c> OpenCall<'c> {
    pub(super) fn new(declarations: &'c Declarations, scheme: &Scheme, span: Span) -> Self {
        let mut unifier = Unifier::default();
        unifier.adopt_projections(Rc::clone(declarations.traits().table.projections()));
        let solved = (scheme.params.iter())
            .map(|param| (param.id, unifier.fresh()))
            .collect();
        Self {
            declarations,
            unifier,
            examined: ExaminedBounds::default(),
            solved,
            span,
        }
    }

    pub(super) fn choosing(mut self, chooser: &GenericParam, target: &Type) -> Self {
        self.solved.insert(chooser.id, target.clone());
        for bound in &chooser.bounds {
            self.accepts(bound, target);
        }
        self
    }

    pub(super) fn accepts(&mut self, bound: &Bound, target: &Type) -> bool {
        let called = bound.substituted(&self.solved);
        self.resolved_may_meet(&called, target)
    }

    fn resolved_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        let bound = self.unifier.resolve_bound(bound);
        let implementor = self.unifier.resolve(implementor);
        self.may_meet(&bound, &implementor)
    }

    fn admits_argument(&mut self, bound: &Bound, argument: Option<Type>) -> bool {
        match (&bound.argument, argument) {
            (Some(wanted), Some(found)) => self.admits(bound, wanted, &found),
            _ => true,
        }
    }
}

impl<'c> BoundSearch<'c> for OpenCall<'c> {
    fn declarations(&self) -> &'c Declarations {
        self.declarations
    }

    fn unifier(&mut self) -> &mut Unifier {
        &mut self.unifier
    }

    fn examined(&mut self) -> &mut ExaminedBounds {
        &mut self.examined
    }

    fn span(&self) -> Span {
        self.span
    }

    fn rows_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        match RowSettlement::new(&self.unifier, self.traits()).select(bound, implementor) {
            Selection::Implemented {
                requirements,
                argument,
            } => {
                self.admits_argument(bound, argument)
                    && (requirements.iter()).all(|required| {
                        self.resolved_may_meet(&required.bound, &required.implementor)
                    })
            }
            Selection::Undecided => true,
            Selection::Missing => implementor.has_vars(),
        }
    }
}
