use super::plan::EmitPlan;
use super::trait_scope::TraitScope;
use crate::core::ModuleId;
use crate::types::TraitMethodInfo;

pub(super) struct TraitPaths<'a> {
    plan: &'a EmitPlan<'a>,
    module: ModuleId,
}

impl<'a> TraitPaths<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>, module: ModuleId) -> Self {
        Self { plan, module }
    }

    pub(super) fn name(&self, method: &TraitMethodInfo) -> String {
        if self.scope().includes(method.trait_binding) {
            method.rust_name.to_string()
        } else {
            self.path(method)
        }
    }

    pub(super) fn path(&self, method: &TraitMethodInfo) -> String {
        self.plan.trait_path(method.trait_binding, self.module)
    }

    pub(super) fn scope(&self) -> TraitScope<'a> {
        self.plan.trait_scope(self.module)
    }
}
