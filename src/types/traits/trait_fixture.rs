use crate::core::{
    BindingId, BindingKind, ImplementorRows, RustTraitDeclaration, TraitMethod, TraitRelations,
    TypeExpr,
};
use crate::types::collection_capabilities::DeclarationLowerings;
use crate::types::declarations::CollectedRustTrait;
use crate::types::declarations::CollectedTrait;
use crate::types::declarations::TraitDeclarationCollector;
use crate::types::written_type_fixture::WrittenTypeFixture;

pub(in crate::types) struct TraitFixture {
    pub(in crate::types) types: WrittenTypeFixture,
}

impl TraitFixture {
    pub(in crate::types) fn new() -> Self {
        Self {
            types: WrittenTypeFixture::new(),
        }
    }

    pub(in crate::types) fn declaration(
        binding: BindingId,
        methods: Vec<TraitMethod>,
    ) -> RustTraitDeclaration {
        RustTraitDeclaration {
            binding,
            path: "Shown".into(),
            resolved_path: "Shown".into(),
            self_variable: binding,
            methods,
            help: None,
            relations: TraitRelations::default(),
            structural: None,
            associated: Vec::new(),
            implementors: ImplementorRows::new(Vec::new()),
        }
    }

    pub(in crate::types) fn rust_trait_declaration(
        &mut self,
        methods: Vec<TraitMethod>,
    ) -> RustTraitDeclaration {
        let binding = self.types.named_trait("shown");
        Self::declaration(binding, methods)
    }

    pub(in crate::types) fn trait_method(
        &mut self,
        signature: TypeExpr,
        default: Option<BindingId>,
    ) -> TraitMethod {
        TraitMethod {
            binding: self.types.binding("method", BindingKind::Local),
            signature,
            default,
        }
    }

    pub(in crate::types) fn default_method(&mut self) -> BindingId {
        self.types.binding("default", BindingKind::Local)
    }

    pub(in crate::types) fn trait_collector(&mut self) -> TraitDeclarationCollector<'_> {
        DeclarationLowerings::trait_collector(&mut self.types.checker)
    }

    pub(in crate::types) fn enter_trait(&mut self, collected: CollectedTrait) {
        let checker = &mut self.types.checker;
        checker.declarations.open_builder().traits().enter_trait(
            collected,
            &mut checker.collected.checking_facts.selfless_methods,
            &mut checker.collected.synthetic_bindings,
        );
    }

    pub(in crate::types) fn enter_rust_trait(&mut self, collected: CollectedRustTrait<'_>) {
        let checker = &mut self.types.checker;
        let traits = checker.declarations.open_builder().traits();
        traits.enter_rust_trait(collected, &mut checker.collected.synthetic_bindings);
    }
}
