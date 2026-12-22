use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::{DeclaredMethod, Implementations};
use crate::core::BindingId;
use crate::types::typed::TypedProgram;
use crate::types::typed_trait_impl::TypedTraitImpl;

pub(super) struct DispatchedMethods<'p> {
    program: &'p TypedProgram,
    implementations: &'p Implementations<'p>,
    known: FxHashMap<BindingId, Rc<[BindingId]>>,
}

impl<'p> DispatchedMethods<'p> {
    pub(super) fn new(program: &'p TypedProgram, implementations: &'p Implementations<'p>) -> Self {
        Self {
            program,
            implementations,
            known: FxHashMap::default(),
        }
    }

    pub(super) fn by_trait(&mut self, trait_binding: BindingId) -> Rc<[BindingId]> {
        if let Some(known) = self.known.get(&trait_binding) {
            return Rc::clone(known);
        }
        let methods: Rc<[BindingId]> = self.selectable_for(trait_binding).into();
        self.known.insert(trait_binding, Rc::clone(&methods));
        methods
    }

    pub(super) fn by_method(&self, method: &DeclaredMethod<'_>) -> Vec<BindingId> {
        let name = self.name(method.declaration.binding);
        let written = self
            .generic_impls()
            .filter(|implementation| implementation.trait_binding == method.trait_binding)
            .flat_map(|implementation| &implementation.methods)
            .map(|written| written.binding)
            .filter(|written| self.name(*written) == name);
        written.chain(method.declaration.default).collect()
    }

    pub(super) fn generically_implemented_traits(
        &self,
    ) -> impl Iterator<Item = BindingId> + use<'p> {
        let impls = self.generic_impls();
        impls.map(|implementation| implementation.trait_binding)
    }

    fn name(&self, method: BindingId) -> &'p str {
        self.program.bindings.get(method).name()
    }

    fn generic_impls(&self) -> impl Iterator<Item = &'p TypedTraitImpl> + use<'p> {
        let impls = self.program.declarations.traits().impls().iter();
        impls.filter(|implementation| !implementation.params.is_empty())
    }

    fn selectable_for(&self, trait_binding: BindingId) -> Vec<BindingId> {
        let reached = self.traits_reached_from(trait_binding);
        let selectable = self.generic_impls();
        let written = selectable
            .filter(|implementation| reached.contains(&implementation.trait_binding))
            .flat_map(|implementation| &implementation.methods)
            .map(|method| method.binding);
        let defaults = reached
            .iter()
            .flat_map(|reached| self.default_methods(*reached));
        written.chain(defaults).collect()
    }

    fn default_methods(&self, trait_binding: BindingId) -> impl Iterator<Item = BindingId> {
        let traits = self.program.declarations.traits().definitions().iter();
        traits
            .filter(move |declared| declared.binding == trait_binding)
            .flat_map(|declared| &declared.methods)
            .filter_map(|method| method.default)
    }

    fn traits_reached_from(&self, trait_binding: BindingId) -> FxHashSet<BindingId> {
        let mut reached = FxHashSet::default();
        let mut pending = vec![trait_binding];
        while let Some(next) = pending.pop() {
            if reached.insert(next) {
                self.add_required_by(next, &mut pending);
            }
        }
        reached
    }

    fn add_required_by(&self, trait_binding: BindingId, pending: &mut Vec<BindingId>) {
        let table = self.program.declarations.traits().table();
        let supertraits = self.implementations.supertraits(trait_binding).iter();
        pending.extend(table.inclusions().included_traits(trait_binding));
        pending.extend(supertraits.map(|supertrait| supertrait.binding));
        pending.extend(table.rows(trait_binding).required_traits());
    }
}
