use rustc_hash::{FxHashMap, FxHashSet};

use super::dependency_graph::DependencyGraph;
use super::error_sites::ErrorSites;
use super::ty::{Scheme, TypeVar};
use super::type_variables::TypeVariables;
use crate::core::BindingId;
use crate::diagnostic::Diagnostics;
use crate::expand::Program;
use crate::source::Span;

pub(super) enum ErrorReach<'g> {
    Nowhere,
    Everywhere,
    Dependents {
        failing: FxHashSet<BindingId>,
        dependencies: &'g DependencyGraph,
    },
}

impl<'g> ErrorReach<'g> {
    pub(super) fn of(
        diagnostics: &Diagnostics,
        program: &Program,
        dependencies: &'g DependencyGraph,
    ) -> Self {
        if !diagnostics.has_errors() {
            return Self::Nowhere;
        }
        let sites = ErrorSites::of(program);
        let failing: Option<Vec<_>> = Self::error_spans(diagnostics)
            .map(|error| sites.definitions_holding(error))
            .collect();
        match failing {
            Some(failing) => Self::Dependents {
                failing: failing.into_iter().flatten().collect(),
                dependencies,
            },
            None => Self::Everywhere,
        }
    }

    pub(super) fn covers(&self, definition: BindingId) -> bool {
        match self {
            Self::Nowhere => false,
            Self::Everywhere => true,
            Self::Dependents {
                failing,
                dependencies,
            } => !dependencies
                .reachable_from(&[definition])
                .is_disjoint(failing),
        }
    }

    pub(super) fn shared_variables(
        &self,
        schemes: &FxHashMap<BindingId, Scheme>,
        variables: TypeVariables,
    ) -> FxHashSet<TypeVar> {
        let Self::Dependents { dependencies, .. } = self else {
            return FxHashSet::default();
        };
        let open_variables = schemes.iter().flat_map(|(definition, scheme)| {
            let open = variables.free_in(&scheme.body).into_iter();
            open.map(|variable| (*definition, variable))
        });
        open_variables
            .filter(|(definition, _)| dependencies.is_shared(*definition))
            .map(|(_, variable)| variable)
            .collect()
    }

    pub(super) fn is_nowhere(&self) -> bool {
        matches!(self, Self::Nowhere)
    }

    fn error_spans(diagnostics: &Diagnostics) -> impl Iterator<Item = Span> {
        let reported = diagnostics.into_iter();
        reported
            .filter(|diagnostic| diagnostic.severity().is_error())
            .map(|error| error.primary().span())
    }
}

#[cfg(test)]
mod tests {
    use super::ErrorReach;
    use crate::core::{BindingId, ItemKind};
    use crate::diagnostic::{Diagnostic, Diagnostics};
    use crate::source::{SourceId, Span};
    use crate::types::problems::TypeProblems;
    use crate::types::{DefinitionGraph, TypedSource};

    struct CallChain {
        source: TypedSource,
        errors: Diagnostics,
    }

    impl CallChain {
        const SOURCE: &str = "(defstruct point :x int)\n\
                              (trait measured (size (fn ((ref self)) int)))\n\
                              (impl measured point (size (measured) 1))\n\
                              (defn last-step () 1)\n\
                              (defn middle-step () (last-step))\n\
                              (defn first-step () (middle-step))\n";
        const UNUSED_SOURCE_INDEX: usize = 1_000_000;

        fn new() -> Self {
            Self {
                source: TypedSource::expand(Self::SOURCE),
                errors: Diagnostics::default(),
            }
        }

        fn failing_in(name: &str) -> Self {
            let mut chain = Self::new();
            let span = chain.span_of(name);
            chain.errors.push(Self::error_at(span));
            chain
        }

        fn failing_in_its_struct() -> Self {
            Self::failing_in_item(|kind| matches!(kind, ItemKind::Struct(..)))
        }

        fn failing_in_its_impl() -> Self {
            Self::failing_in_item(|kind| matches!(kind, ItemKind::Impl(..)))
        }

        fn failing_in_item(is_failing: impl Fn(&ItemKind) -> bool) -> Self {
            let mut chain = Self::new();
            let mut items = chain.source.program().entry_module().items.iter();
            let failing_span = items
                .find(|item| is_failing(&item.kind))
                .map(|item| item.span)
                .expect("the source declares the item");
            chain.errors.push(Self::error_at(failing_span));
            chain
        }

        fn error_at(span: Span) -> Diagnostic {
            TypeProblems::cannot_infer(span)
        }

        fn span_of(&self, name: &str) -> Span {
            let binding = self.named(name);
            let graph = DefinitionGraph::of(self.source.program());
            let mut definitions = graph.definitions().iter();
            definitions
                .find(|definition| definition.binding == binding)
                .map(|definition| definition.span)
                .expect("the source defines the name")
        }

        fn named(&self, name: &str) -> BindingId {
            let bindings = &self.source.program().bindings;
            bindings
                .ids()
                .find(|binding| bindings.get(*binding).name() == name)
                .expect("the source defines the name")
        }

        fn covers(&self, name: &str) -> bool {
            let graph = DefinitionGraph::of(self.source.program());
            ErrorReach::of(&self.errors, self.source.program(), graph.dependencies())
                .covers(self.named(name))
        }
    }

    #[test]
    fn no_error_reaches_nowhere() {
        assert!(!CallChain::new().covers("last-step"));
    }

    #[test]
    fn an_error_covers_its_own_definition() {
        assert!(CallChain::failing_in("last-step").covers("last-step"));
    }

    #[test]
    fn an_error_covers_each_definition_that_depends_on_its_own() {
        assert!(CallChain::failing_in("last-step").covers("first-step"));
    }

    #[test]
    fn an_error_does_not_cover_what_its_definition_calls() {
        assert!(!CallChain::failing_in("first-step").covers("last-step"));
    }

    #[test]
    fn an_error_in_a_type_declaration_covers_every_definition() {
        assert!(CallChain::failing_in_its_struct().covers("last-step"));
    }

    #[test]
    fn an_error_at_a_whole_impl_covers_every_definition() {
        assert!(CallChain::failing_in_its_impl().covers("last-step"));
    }

    #[test]
    fn an_error_outside_every_definition_covers_every_definition() {
        let mut chain = CallChain::new();
        let outside = Span::new(SourceId::new(CallChain::UNUSED_SOURCE_INDEX), 0..1);
        chain.errors.push(CallChain::error_at(outside));
        assert!(chain.covers("last-step"));
    }

    #[test]
    fn a_warning_beside_an_error_does_not_cover_its_definition() {
        let mut chain = CallChain::failing_in("first-step");
        let warned = chain.span_of("last-step");
        (chain.errors).push(TypeProblems::unreachable_arm(warned, None));
        assert!(!chain.covers("last-step"));
    }
}
