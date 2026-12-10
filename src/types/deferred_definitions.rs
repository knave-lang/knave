use rustc_hash::FxHashSet;

use super::written_bodies::WrittenBodies;
use crate::core::BindingId;
use crate::expand::Program;

pub struct DeferredDefinitions;

impl DeferredDefinitions {
    pub fn of(program: &Program, written: &WrittenBodies) -> FxHashSet<BindingId> {
        let always_checked = Self::always_checked(program, written);
        program
            .modules
            .iter()
            .filter(|module| module.id != program.entry.module)
            .filter(|module| module.is_embedded())
            .flat_map(|module| module.definitions())
            .map(|(binding, _)| binding)
            .filter(|binding| !always_checked.contains(binding))
            .chain(program.pending_definitions.undecoded())
            .collect()
    }

    fn always_checked(program: &Program, written: &WrittenBodies) -> FxHashSet<BindingId> {
        written
            .iter()
            .chain(program.string_view)
            .chain(program.checked_roots.iter().copied())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::DeferredDefinitions;
    use crate::core::{BindingId, CoreModule, ModulePath};
    use crate::expand::Program;
    use crate::modules::ReservedModulePaths;
    use crate::types::TypedSource;
    use crate::types::written_bodies::WrittenBodies;

    struct PreludeModuleFixture {
        source: TypedSource,
    }

    impl PreludeModuleFixture {
        const MODULE: &str = "
            (trait named
              (name (fn ((ref self)) i64) (self) 1)
              (rank (fn ((ref self)) i64)))
            (defstruct car :year i64)
            (impl named car
              (rank (c) (:year c)))
            (defn helper () 1)
            (defn main ())";
        const METHOD_BODIES: usize = 2;

        fn new() -> Self {
            let mut fixture = Self::written();
            fixture.source.embed_entry();
            fixture.source.detach_entry();
            fixture
        }

        fn written() -> Self {
            let mut source = TypedSource::expand(Self::MODULE);
            source.move_entry_to(ModulePath::new(ReservedModulePaths::PRELUDE));
            Self { source }
        }

        fn detached_written() -> Self {
            let mut fixture = Self::written();
            fixture.source.detach_entry();
            fixture
        }

        fn program(&self) -> &Program {
            self.source.program()
        }

        fn module(&self) -> &CoreModule {
            self.program()
                .modules
                .last()
                .expect("the module is expanded")
        }

        fn definition(&self, name: &str) -> BindingId {
            let bindings = &self.program().bindings;
            self.module()
                .definitions()
                .map(|(binding, _)| binding)
                .find(|binding| bindings.get(*binding).name() == name)
                .expect("the module defines the name")
        }

        fn defers(&self, name: &str) -> bool {
            self.defers_binding(self.definition(name))
        }

        fn defers_binding(&self, binding: BindingId) -> bool {
            DeferredDefinitions::of(self.program(), &WrittenBodies::of(&self.program().modules))
                .contains(&binding)
        }

        fn methods(&self) -> Vec<BindingId> {
            self.module()
                .items
                .iter()
                .flat_map(|item| item.kind.method_bodies())
                .collect()
        }
    }

    #[test]
    fn a_prelude_function_waits_for_a_reference() {
        assert!(PreludeModuleFixture::new().defers("helper"));
    }

    #[test]
    fn a_written_module_at_the_prelude_path_never_waits() {
        assert!(!PreludeModuleFixture::detached_written().defers("helper"));
    }

    #[test]
    fn an_embedded_entry_never_waits() {
        let mut fixture = PreludeModuleFixture::written();
        fixture.source.embed_entry();
        assert!(!fixture.defers("helper"));
    }

    #[test]
    fn a_written_definition_never_waits() {
        let source = TypedSource::expand("(defn helper () 1) (defn main ())");
        let program = source.program();
        let helper = program
            .entry_module()
            .definitions()
            .map(|(binding, _)| binding)
            .next()
            .expect("the module defines a function");
        assert!(
            !DeferredDefinitions::of(program, &WrittenBodies::of(&program.modules))
                .contains(&helper)
        );
    }

    #[test]
    fn every_method_body_never_waits() {
        let fixture = PreludeModuleFixture::new();
        let methods = fixture.methods();
        assert_eq!(methods.len(), PreludeModuleFixture::METHOD_BODIES);
        assert!(!methods.iter().any(|method| fixture.defers_binding(*method)));
    }

    #[test]
    fn a_checked_root_never_waits() {
        let mut fixture = PreludeModuleFixture::new();
        let helper = fixture.definition("helper");
        fixture.source.check_also(helper);
        assert!(!fixture.defers("helper"));
    }

    #[test]
    fn the_string_view_never_waits() {
        let source = TypedSource::expand("(defn main ())");
        let program = source.program();
        let view = program.string_view.expect("the prelude views strings");
        assert!(
            !DeferredDefinitions::of(program, &WrittenBodies::of(&program.modules)).contains(&view)
        );
    }
}
