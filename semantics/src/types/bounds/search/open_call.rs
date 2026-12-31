use std::rc::Rc;

use rustc_hash::FxHashMap;

use super::argument_adoption::ArgumentAdoption;
use super::bound_search::BoundSearch;
use super::examined_bounds::ExaminedBounds;
use crate::source::Span;
use crate::types::declarations::Declarations;
use crate::types::obligations::{MissingRowDecision, ObligationPass, Requirement, Selection};
use crate::types::row_settlement::RowSettlement;
use crate::types::ty::{Bound, GenericId, GenericParam, Scheme, Type, TypeVar};
use crate::types::unification::Unifier;

pub(in crate::types) struct OpenCall<'c> {
    declarations: &'c Declarations,
    unifier: Unifier,
    examined: ExaminedBounds,
    solved: FxHashMap<GenericId, Type>,
    required: Rc<[Requirement]>,
    refused: Vec<Bound>,
    span: Span,
}

impl<'c> OpenCall<'c> {
    pub(in crate::types) const DEFERRING_PASSES_OF_A_COMPONENT: usize = 2;

    pub(in crate::types) fn new(
        declarations: &'c Declarations,
        scheme: &Scheme,
        span: Span,
    ) -> Self {
        let mut unifier = Unifier::from(Rc::clone(declarations.traits().table.projections()));
        let solved = (scheme.params.iter())
            .map(|param| (param.id, unifier.fresh()))
            .collect();
        Self {
            declarations,
            unifier,
            examined: ExaminedBounds::default(),
            solved,
            required: Rc::default(),
            refused: Vec::new(),
            span,
        }
    }

    pub(in crate::types) fn choosing(mut self, chooser: &GenericParam, target: &Type) -> Self {
        if let Type::Var(chosen) = self.solved[&chooser.id] {
            for bound in &chooser.bounds {
                (self.unifier).add_bound(chosen, bound.substituted(&self.solved));
            }
            self.unifier.bind(chosen, target.clone());
            self.required = self.requirements(chosen, target);
        }
        self
    }

    fn requirements(&self, chosen: TypeVar, target: &Type) -> Rc<[Requirement]> {
        (self.unifier.bounds(chosen).iter())
            .map(|bound| Requirement {
                bound: bound.clone(),
                implementor: target.clone(),
            })
            .collect()
    }

    pub(in crate::types) fn finished_after(mut self, deferring_passes: usize) -> Self {
        for _ in 0..deferring_passes {
            self.settle_parameters();
        }
        self.run_final_pass();
        self
    }

    fn settle_parameters(&mut self) {
        self.start_pass();
        for required in Rc::clone(&self.required).iter() {
            self.resolved_may_meet(&required.bound, &required.implementor);
        }
    }

    fn run_final_pass(&mut self) {
        self.start_pass();
        self.refused = (Rc::clone(&self.required).iter())
            .filter(|required| !self.resolved_may_meet(&required.bound, &required.implementor))
            .map(|required| required.bound.clone())
            .collect();
    }

    pub(in crate::types) fn is_accepted(&self) -> bool {
        self.refused.is_empty()
    }

    pub(in crate::types) fn refuses(&self, bound: &Bound) -> bool {
        self.refused.contains(&bound.substituted(&self.solved))
    }

    fn start_pass(&mut self) {
        self.examined = ExaminedBounds::default();
    }

    fn resolved_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        let bound = self.unifier.resolve_bound(bound);
        let implementor = self.unifier.resolve(implementor);
        self.may_meet(&bound, &implementor)
    }

    fn adopts(&mut self, bound: &Bound, argument: &Type) -> bool {
        let traits = self.traits();
        ArgumentAdoption::new(&mut self.unifier, traits)
            .adopt(bound, argument, self.span)
            .is_ok()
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

    fn rows_may_meet(&mut self, bound: &Bound, implementor: &Type) -> bool {
        match RowSettlement::new(&self.unifier, self.traits()).select(bound, implementor) {
            Selection::Implemented {
                requirements,
                argument,
            } => {
                argument.is_none_or(|argument| self.adopts(bound, &argument))
                    && (requirements.iter()).all(|required| {
                        self.resolved_may_meet(&required.bound, &required.implementor)
                    })
            }
            Selection::Undecided => true,
            Selection::Missing => !MissingRowDecision::new(&self.unifier, ObligationPass::Final)
                .is_final(bound, implementor),
        }
    }
}
