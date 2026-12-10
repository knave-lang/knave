use rustc_hash::FxHashSet;

use super::module_items::ModuleItems;
use crate::core::{BindingId, ModuleId};
use crate::types::{TypedProgram, TypedTrait, TypedTraitImpl};

pub struct ModuleDeclarations<'d> {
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
