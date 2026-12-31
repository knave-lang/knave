use crate::core::BindingId;
use crate::diagnostic::{Diagnostic, DiagnosticCode};
use crate::typed_fixtures::TypedSource;
use crate::types::DroppedInlineSchemes;
use crate::types::checker::TypeChecker;
use crate::types::declarations::DeclarationCollection;
use crate::types::program::DefinitionGraph;
use crate::types::ty::Type;

pub(in crate::types) struct CollectedProgramFixture {
    checker: TypeChecker,
    source: TypedSource,
}

impl CollectedProgramFixture {
    pub(in crate::types) fn new(source: &str) -> Self {
        let source = TypedSource::expand(source);
        let program = source.program();
        let mut checker = TypeChecker::new::<DroppedInlineSchemes>(program.bindings.clone());
        let graph = DefinitionGraph::of(program);
        DeclarationCollection::new(&mut checker).collect(&program.modules, &graph);
        Self { checker, source }
    }

    pub(in crate::types) fn checker(&mut self) -> &mut TypeChecker {
        &mut self.checker
    }

    pub(in crate::types) fn checker_and_graph(
        &mut self,
    ) -> (&mut TypeChecker, DefinitionGraph<'_>) {
        let graph = DefinitionGraph::of(self.source.program());
        (&mut self.checker, graph)
    }

    pub(in crate::types) fn type_named(&self, name: &str) -> Type {
        Type::Named(self.binding_named(name), Vec::new())
    }

    pub(in crate::types) fn follows_reported_error(&self, name: &str) -> bool {
        let outcomes = &self.checker.schemes.outcomes;
        outcomes.follows_reported_error(self.binding_named(name))
    }

    pub(in crate::types) fn reported_codes(&self) -> Vec<Option<&DiagnosticCode>> {
        (&self.checker.reports.diagnostics)
            .into_iter()
            .map(Diagnostic::code)
            .collect()
    }

    fn binding_named(&self, name: &str) -> BindingId {
        self.source.binding_named(name)
    }
}
