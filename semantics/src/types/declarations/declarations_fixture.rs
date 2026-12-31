use rustc_hash::{FxHashMap, FxHashSet};

use super::collected_impl::CollectedImpl;
use super::declarations::Declarations;
use super::declarations_builder::DeclarationsBuilder;
use super::declared_traits::DeclaredTraits;
use super::declared_types::DeclaredTypes;
use super::trait_declarations::TraitDeclarations;
use super::type_declarations::TypeDeclarations;
use crate::core::{BindingId, ItemKind};
use crate::typed_fixtures::TypedSource;
use crate::types::display::{NameDisplay, TypeDisplay};
use crate::types::explanation_sources::ExplanationSources;
use crate::types::implementation_check::ImplementationCheck;
use crate::types::implementation_collector::ImplementationCollector;
use crate::types::impls::ImplItem;
use crate::types::traits::DerivableTraits;
use crate::types::traits::DeriveBlockers;
use crate::types::traits::DeriveCatalog;
use crate::types::traits::DeriveRules;
use crate::types::traits::TraitBoxing;
use crate::types::ty::{Bound, GenericId, GenericParam};
use crate::types::variant_payloads::VariantPayloads;
use crate::types::{Type, TypedProgram};

pub(in crate::types) struct DeclarationsFixture {
    source: TypedSource,
    program: TypedProgram,
    declarations: Declarations,
    unchanged_structs: FxHashSet<BindingId>,
}

impl DeclarationsFixture {
    pub(in crate::types) fn new(source: &str) -> Self {
        let source = TypedSource::expand(source);
        let mut program = source.typed();
        let declarations = std::mem::take(&mut program.declarations);
        Self {
            source,
            program,
            declarations,
            unchanged_structs: FxHashSet::default(),
        }
    }

    pub(in crate::types) fn declarations(&self) -> &Declarations {
        &self.declarations
    }

    pub(in crate::types) fn declare_generic(&mut self, generic: GenericId, bounds: Vec<Bound>) {
        let param = GenericParam {
            id: generic,
            name: "T".into(),
            bounds,
        };
        self.program.generics.insert(generic, param);
    }

    pub(in crate::types) fn types(&self) -> &TypeDeclarations {
        self.declarations.types()
    }

    pub(in crate::types) fn trait_boxing(&self) -> TraitBoxing<'_> {
        TraitBoxing::new(self.declarations.traits(), &self.program.bindings)
    }

    pub(in crate::types) fn declared_types(&self) -> DeclaredTypes<'_> {
        DeclaredTypes::new(self.declarations.types())
    }

    pub(in crate::types) fn declared_traits(&self) -> DeclaredTraits<'_> {
        DeclaredTraits::new(self.declarations.traits())
    }

    pub(in crate::types) fn program_bindings(&self) -> &crate::core::BindingArena {
        &self.program.bindings
    }

    pub(in crate::types) fn modules(&self) -> &[crate::core::CoreModule] {
        &self.source.program().modules
    }

    pub(in crate::types) fn derive_catalog(&self) -> DeriveCatalog {
        DeriveCatalog::of(self.modules(), &self.declarations.traits().structural)
    }

    pub(in crate::types) fn derive_rules<'a>(
        &'a self,
        changed_structs: &'a FxHashSet<BindingId>,
    ) -> DeriveRules<'a> {
        DeriveRules::of(&self.declarations, changed_structs)
    }

    pub(in crate::types) fn explanation_sources(&self) -> ExplanationSources<'_> {
        ExplanationSources {
            declarations: &self.declarations,
            bindings: &self.program.bindings,
            display: self.display(),
            names: NameDisplay::new(&self.program.bindings).outside_messages(),
            derive_rules: self.derive_rules(&self.unchanged_structs),
        }
    }

    pub(in crate::types) fn derivable_traits(&self) -> DerivableTraits<'_> {
        DerivableTraits::new(self.declarations.traits())
    }

    pub(in crate::types) fn derive_blockers(&self) -> DeriveBlockers<'_> {
        DeriveBlockers::new(
            &self.declarations,
            VariantPayloads::new(self.declarations.types()),
        )
    }

    pub(in crate::types) fn implementation_check(&self) -> ImplementationCheck<'_> {
        ImplementationCheck::new(&self.program.bindings, &self.declarations, self.display())
    }

    fn display(&self) -> TypeDisplay<'_> {
        TypeDisplay::of_declarations(
            &self.program.bindings,
            &self.program.generics,
            &self.declarations,
        )
        .outside_messages()
    }

    pub(in crate::types) fn impl_item(&self, trait_name: &str) -> ImplItem<'_> {
        let trait_binding = self.trait_named(trait_name);
        self.source
            .program()
            .modules
            .iter()
            .flat_map(|module| module.items.iter().map(move |item| (module.id, item)))
            .find_map(|(module, item)| match &item.kind {
                ItemKind::Impl(binding, implementor, associated, methods)
                    if *binding == trait_binding =>
                {
                    Some(ImplItem {
                        module,
                        trait_binding,
                        implementor,
                        associated,
                        methods,
                    })
                }
                _ => None,
            })
            .expect("the source implements the trait")
    }

    pub(in crate::types) fn implementation_collector(&self) -> ImplementationCollector<'_> {
        ImplementationCollector::new(self.declared_traits())
    }

    pub(in crate::types) fn builder(&mut self) -> DeclarationsBuilder<'_> {
        self.declarations.open_builder()
    }

    pub(in crate::types) fn record_impl_params(
        &mut self,
        position: usize,
        params: Vec<GenericParam>,
    ) {
        self.declarations.record_impl_params(position, params);
    }

    pub(in crate::types) fn enter_impl(&mut self, collected: CollectedImpl) {
        let mut synthetic = Default::default();
        let traits = self.declarations.open_builder().traits();
        traits.enter_impl(collected, &mut synthetic);
    }

    pub(in crate::types) fn traits(&self) -> &TraitDeclarations {
        self.declarations.traits()
    }

    pub(in crate::types) fn generics(&self) -> &FxHashMap<GenericId, GenericParam> {
        &self.program.generics
    }

    pub(in crate::types) fn binding(&self, name: &str) -> BindingId {
        self.binding_named(name, &|_| true)
    }

    pub(in crate::types) fn trait_named(&self, name: &str) -> BindingId {
        self.binding_named(name, &|binding| {
            self.declarations.traits().table.get(binding).is_some()
        })
    }

    pub(in crate::types) fn rust_type_named(&self, name: &str) -> BindingId {
        let types = self.declarations.types();
        self.binding_named(name, &|binding| types.rust_types.get(binding).is_some())
    }

    pub(in crate::types) fn type_named(&self, name: &str) -> BindingId {
        let types = self.declarations.types();
        self.binding_named(name, &|binding| {
            types.structs.get(binding).is_some() || types.enums.get(binding).is_some()
        })
    }

    pub(in crate::types) fn parameter(&self, function: &str) -> Type {
        let definition = self
            .program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
            .find(|definition| self.program.bindings.get(definition.binding).name() == function)
            .expect("the source defines the function");
        let Type::Function(_, parameters, _) = &definition.scheme.body else {
            panic!("a defn has a function type");
        };
        parameters[0].clone()
    }

    fn binding_named(&self, name: &str, declared: &dyn Fn(BindingId) -> bool) -> BindingId {
        self.program
            .bindings
            .ids()
            .find(|binding| {
                self.program.bindings.get(*binding).name() == name && declared(*binding)
            })
            .expect("the source declares the name")
    }
}
