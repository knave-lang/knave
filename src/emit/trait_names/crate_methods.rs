use super::crate_items::CrateItems;
use super::joint_bounds::JointBounds;
use crate::core::BindingId;
use crate::emit::trait_scopes::TraitScopes;
use crate::types::TypedProgram;

pub(super) struct CrateMethods<'m, 'p> {
    program: &'p TypedProgram,
    scopes: &'m TraitScopes<'p>,
    bounds: &'m JointBounds<'m, 'p>,
    items: CrateItems<'p>,
}

impl<'m, 'p> CrateMethods<'m, 'p> {
    pub fn new(
        program: &'p TypedProgram,
        scopes: &'m TraitScopes<'p>,
        bounds: &'m JointBounds<'m, 'p>,
    ) -> Self {
        Self {
            program,
            scopes,
            bounds,
            items: CrateItems::new(program),
        }
    }

    pub fn may_run_in_calls_of(&self, trait_binding: BindingId) -> bool {
        let is_from_a_crate = |binding| self.items.may_include_the_trait(binding);
        self.may_be_on_an_implementor(trait_binding)
            || (self.bounds).bring_a_trait_beside(trait_binding, &is_from_a_crate)
            || (self.scopes).import_a_trait_beside(trait_binding, &is_from_a_crate)
    }

    fn may_be_on_an_implementor(&self, trait_binding: BindingId) -> bool {
        (self.program.declarations.traits().impls().iter())
            .filter(|implementation| implementation.trait_binding == trait_binding)
            .any(|implementation| self.items.may_be_in(&implementation.implementor))
    }
}
