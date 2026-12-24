use super::checker::TypeChecker;
use super::declaration_collection::DeclarationCollection;
use super::graph::DefinitionGraph;
use super::runs::RoundFacts;
use super::ty::Type;
use super::{DroppedInlineSchemes, TypedSource};

pub(super) struct CollectedProgramFixture {
    pub(super) checker: TypeChecker,
    pub(super) source: TypedSource,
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

    pub(super) fn type_named(&self, name: &str) -> Type {
        Type::Named(self.source.binding_named(name), Vec::new())
    }
}
