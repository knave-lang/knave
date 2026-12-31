use rustc_hash::FxHashMap;

use super::obligation_pass::ObligationPass;
use super::obligation_solver::ObligationSolver;
use super::solver_event::SolverEvent;
use super::solver_sources::SolverSources;
use super::solver_state::SolverState;
use crate::core::PrimitiveType;
use crate::source::{SourceId, Span};
use crate::types::bounds::ImpliedBounds;
use crate::types::declarations::DeclarationsFixture;
use crate::types::obligations::{Obligation, ObligationSite};
use crate::types::ty::{Bound, GenericId, GenericParam, Type};
use crate::types::unifier::Unifier;

pub(in crate::types) struct ObligationSolverFixture {
    declarations: DeclarationsFixture,
    unifier: Unifier,
    implied_bounds: ImpliedBounds,
    generics: FxHashMap<GenericId, GenericParam>,
}

impl ObligationSolverFixture {
    const SOURCE: &'static str = "
        (defstruct point :x int)
        (defn same? (a b) (= a b))
        (defn main ()
          (println (same? 1 2))
          (println (= (vec 1) (vec 2)))
          (println 3))";

    pub(in crate::types) fn new() -> Self {
        Self {
            declarations: DeclarationsFixture::new(Self::SOURCE),
            unifier: Unifier::default(),
            implied_bounds: ImpliedBounds::default(),
            generics: FxHashMap::default(),
        }
    }

    pub(in crate::types) fn discharge(
        &mut self,
        obligations: Vec<Obligation>,
        pass: ObligationPass,
    ) -> Vec<SolverEvent> {
        let sources = SolverSources {
            declarations: self.declarations.declarations(),
            generics: &self.generics,
        };
        let state = SolverState {
            unifier: &mut self.unifier,
            implied_bounds: &mut self.implied_bounds,
        };
        ObligationSolver::new(state, sources, pass).discharge_all(obligations)
    }

    pub(in crate::types) fn kinds(events: &[SolverEvent]) -> Vec<&'static str> {
        events
            .iter()
            .map(|event| match event {
                SolverEvent::MissingTrait { .. } => "missing trait",
                SolverEvent::StructuralUse { .. } => "structural use",
                SolverEvent::UnprovenBound { .. } => "unproven bound",
            })
            .collect()
    }

    pub(in crate::types) fn obligation(&self, bound: Bound, implementor: Type) -> Obligation {
        Obligation {
            bound,
            implementor,
            site: ObligationSite { span: Self::span() },
        }
    }

    pub(in crate::types) fn trait_bound(&self, name: &str) -> Bound {
        Bound::plain(self.declarations.trait_named(name))
    }

    pub(in crate::types) fn trait_bound_with(&self, name: &str, argument: Type) -> Bound {
        Bound::with_argument(self.declarations.trait_named(name), argument)
    }

    pub(in crate::types) fn point(&self) -> Type {
        Type::Named(self.declarations.type_named("point"), Vec::new())
    }

    pub(in crate::types) fn vec_of(&self, element: Type) -> Type {
        Type::Named(self.declarations.rust_type_named("vec"), vec![element])
    }

    pub(in crate::types) fn int() -> Type {
        Type::Primitive(PrimitiveType::I64)
    }

    pub(in crate::types) fn text() -> Type {
        Type::Primitive(PrimitiveType::Str)
    }

    pub(in crate::types) fn boolean() -> Type {
        Type::Primitive(PrimitiveType::Bool)
    }

    pub(in crate::types) fn var(&mut self) -> Type {
        self.unifier.fresh()
    }

    pub(in crate::types) fn bind(&mut self, var: &Type, value: Type) {
        let bound = self.unifier.unify(var, &value, Self::span());
        assert!(bound.is_ok(), "a fresh variable takes any type");
    }

    pub(in crate::types) fn bounds_of(&self, var: &Type) -> Vec<Bound> {
        let Type::Var(var) = var else {
            panic!("bounds_of takes a variable")
        };
        self.unifier.bounds(*var).to_vec()
    }

    pub(in crate::types) fn unbounded_generic(&mut self) -> Type {
        let generic = GenericId::new(0);
        self.unifier.register_generic(generic, Vec::new());
        self.generics.insert(
            generic,
            GenericParam {
                id: generic,
                name: "T".into(),
                bounds: Vec::new(),
            },
        );
        Type::Generic(generic)
    }

    pub(in crate::types) fn deferred_count(&mut self) -> usize {
        self.unifier.obligations().take().len()
    }

    pub(in crate::types) fn structural_argument(events: &[SolverEvent]) -> Option<Type> {
        events.iter().find_map(|event| match event {
            SolverEvent::StructuralUse { bound, .. } => bound.argument.clone(),
            _ => None,
        })
    }

    fn span() -> Span {
        Span::new(SourceId::new(0), 0..0)
    }
}
