use super::plan::EmitPlan;
use super::plan::traits::TraitScope;
use super::type_parameters::TypeParameters;
use crate::core::ModuleId;
use crate::types::TraitMethodInfo;

pub(super) struct TraitPaths<'a> {
    plan: &'a EmitPlan<'a>,
    module: ModuleId,
    type_parameters: TypeParameters<'a>,
}

impl<'a> TraitPaths<'a> {
    pub(super) fn new(
        plan: &'a EmitPlan<'a>,
        module: ModuleId,
        type_parameters: TypeParameters<'a>,
    ) -> Self {
        Self {
            plan,
            module,
            type_parameters,
        }
    }

    pub(super) fn unhidden_name(&self, method: &TraitMethodInfo) -> String {
        let name = self.name(method);
        if self.type_parameters.hide(&name) {
            format!("self::{name}")
        } else {
            name
        }
    }

    pub(super) fn name(&self, method: &TraitMethodInfo) -> String {
        if self.scope().includes(method.trait_binding) {
            method.rust_name.to_string()
        } else {
            self.path(method)
        }
    }

    pub(super) fn path(&self, method: &TraitMethodInfo) -> String {
        self.plan.paths.to_trait(method.trait_binding, self.module)
    }

    pub(super) fn scope(&self) -> TraitScope<'a> {
        self.plan.trait_scopes.of_module(self.module)
    }
}
