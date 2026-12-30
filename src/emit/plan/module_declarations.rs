use rustc_hash::FxHashSet;

use super::module_items::ModuleItems;
use crate::core::{BindingId, ModuleId};
use crate::types::{TypedProgram, TypedTrait, TypedTraitImpl};

pub(in crate::emit::plan) struct ModuleDeclarations<'d> {
    program: &'d TypedProgram,
    items: &'d ModuleItems,
}

enum ModuleDeclaration<'d> {
    Item(ModuleId, BindingId),
    Trait(&'d TypedTrait),
    Impl(&'d TypedTraitImpl),
}

impl<'d> ModuleDeclarations<'d> {
    pub fn new(program: &'d TypedProgram, items: &'d ModuleItems) -> Self {
        Self { program, items }
    }

    pub fn walked_modules(&self) -> FxHashSet<ModuleId> {
        let mut modules: FxHashSet<ModuleId> =
            self.all().map(|declaration| declaration.module()).collect();
        modules.remove(&self.program.entry);
        modules
    }

    pub fn bodies(&self) -> Vec<(ModuleId, BindingId)> {
        let mut bodies = Vec::new();
        for declaration in self.all() {
            declaration.add_bodies_to(&mut bodies);
        }
        bodies
    }

    fn all(&self) -> impl Iterator<Item = ModuleDeclaration<'d>> + '_ {
        let traits = self.program.declarations.traits();
        let items =
            (self.items.held()).map(|(module, binding)| ModuleDeclaration::Item(module, binding));
        let definitions = traits.definitions().iter().map(ModuleDeclaration::Trait);
        let impls = traits.impls().iter().map(ModuleDeclaration::Impl);
        items.chain(definitions).chain(impls)
    }
}

impl ModuleDeclaration<'_> {
    fn module(&self) -> ModuleId {
        match self {
            Self::Item(module, _) => *module,
            Self::Trait(definition) => definition.module,
            Self::Impl(implementation) => implementation.module,
        }
    }

    fn add_bodies_to(&self, bodies: &mut Vec<(ModuleId, BindingId)>) {
        let module = self.module();
        match self {
            Self::Item(_, binding) => bodies.push((module, *binding)),
            Self::Trait(definition) => bodies.extend(
                (definition.methods.iter())
                    .filter_map(|method| method.default)
                    .map(|default| (module, default)),
            ),
            Self::Impl(implementation) => bodies
                .extend((implementation.methods.iter()).map(|method| (module, method.binding))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ModuleDeclarations;
    use crate::emit::plan::module_items::ModuleItems;
    use crate::typed_fixtures::TypedSource;
    use crate::types::TypedProgram;

    struct ModuleDeclarationsFixture {
        program: TypedProgram,
        items: ModuleItems,
    }

    impl ModuleDeclarationsFixture {
        const LABELS_A_CAR: &str = "
            (use kernel trait)
            (defstruct car :size u16)
            (trait labeled
              (size-of (fn ((ref self)) u16))
              (label (fn ((ref self)) (ref str)) \"car\"))
            (impl labeled car
              (size-of (c) (:size c)))
            (defn main () (println (label (->car :size 3))))";

        fn new() -> Self {
            let mut source = TypedSource::expand(Self::LABELS_A_CAR);
            source.detach_entry();
            let program = source.typed();
            Self {
                program,
                items: ModuleItems::default(),
            }
        }

        fn declarations(&self) -> ModuleDeclarations<'_> {
            ModuleDeclarations::new(&self.program, &self.items)
        }
    }

    #[test]
    fn each_impl_method_is_a_body_of_the_impl_module() {
        let fixture = ModuleDeclarationsFixture::new();
        let bodies = fixture.declarations().bodies();
        let impls = fixture.program.declarations.traits().impls();
        assert!(
            impls
                .iter()
                .any(|implementation| !implementation.methods.is_empty())
        );
        for implementation in impls {
            for method in &implementation.methods {
                assert!(bodies.contains(&(implementation.module, method.binding)));
            }
        }
    }

    #[test]
    fn each_trait_default_is_a_body_of_the_trait_module() {
        let fixture = ModuleDeclarationsFixture::new();
        let bodies = fixture.declarations().bodies();
        let definitions = fixture.program.declarations.traits().definitions();
        let defaults: Vec<_> = (definitions.iter())
            .flat_map(|definition| {
                (definition.methods.iter())
                    .filter_map(|method| method.default)
                    .map(|default| (definition.module, default))
            })
            .collect();
        assert!(
            !defaults.is_empty(),
            "the prelude gives a trait a default method"
        );
        assert!(defaults.iter().all(|body| bodies.contains(body)));
    }

    #[test]
    fn each_impl_module_but_the_entry_is_walked() {
        let fixture = ModuleDeclarationsFixture::new();
        let walked = fixture.declarations().walked_modules();
        let impls = fixture.program.declarations.traits().impls();
        let outside_entry = (impls.iter())
            .map(|implementation| implementation.module)
            .filter(|module| *module != fixture.program.entry);
        let mut checked = 0;
        for module in outside_entry {
            assert!(walked.contains(&module));
            checked += 1;
        }
        assert!(
            checked > 0,
            "the prelude implements a trait outside the entry"
        );
    }
}
