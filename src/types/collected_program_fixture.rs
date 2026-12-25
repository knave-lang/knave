use super::checker::TypeChecker;
use super::declaration_collection::DeclarationCollection;
use super::graph::DefinitionGraph;
use super::runs::RoundFacts;
use super::ty::Type;
use super::{DroppedInlineSchemes, TypedSource};
use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, DiagnosticCode};

pub(super) struct CollectedProgramFixture {
    checker: TypeChecker,
    source: TypedSource,
}

impl CollectedProgramFixture {
    pub(super) fn new(source: &str) -> Self {
        let source = TypedSource::expand(source);
        let program = source.program();
        let mut checker = TypeChecker::new::<DroppedInlineSchemes>(program.bindings.clone());
        let graph = DefinitionGraph::of(program);
        DeclarationCollection::new(&mut checker).collect(
            &program.modules,
            &graph,
            &RoundFacts::default(),
        );
        Self { checker, source }
    }

    pub(super) fn checker(&mut self) -> &mut TypeChecker {
        &mut self.checker
    }

    pub(super) fn checker_and_graph(&mut self) -> (&mut TypeChecker, DefinitionGraph<'_>) {
        let graph = DefinitionGraph::of(self.source.program());
        (&mut self.checker, graph)
    }

    pub(super) fn type_named(&self, name: &str) -> Type {
        Type::Named(self.binding_named(name), Vec::new())
    }

    pub(super) fn follows_reported_error(&self, name: &str) -> bool {
        let outcomes = &self.checker.schemes.outcomes;
        outcomes.follows_reported_error(self.binding_named(name))
    }

    pub(super) fn reported_codes(&self) -> Vec<Option<&DiagnosticCode>> {
        (&self.checker.reports.diagnostics)
            .into_iter()
            .map(Diagnostic::code)
            .collect()
    }

    fn binding_named(&self, name: &str) -> BindingId {
        self.source.binding_named(name)
    }
}
