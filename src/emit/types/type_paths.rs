use knave_expand::mangle::NameMangler;

use crate::core::{BindingId, ModuleId};
use crate::emit::field_trait_path::FieldTraitPath;
use crate::emit::plan::EmitPlan;
use crate::types::TypedProgram;

#[derive(Clone, Copy)]
pub(in crate::emit) struct TypePaths<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    module: ModuleId,
}

impl<'a> TypePaths<'a> {
    pub(in crate::emit) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        module: ModuleId,
    ) -> Self {
        Self {
            program,
            plan,
            module,
        }
    }

    pub(in crate::emit) fn of_type(&self, binding: BindingId) -> String {
        match self.plan.item(binding) {
            Some(_) => self.plan.path_to(binding, self.module),
            None => NameMangler::type_name(self.program.bindings.get(binding).name()),
        }
    }

    pub(in crate::emit) fn of_trait(&self, binding: BindingId) -> String {
        self.plan.trait_path(binding, self.module)
    }

    pub(super) fn of_field_trait(&self, binding: BindingId) -> Option<String> {
        FieldTraitPath::new(self.program).of(binding, self.module)
    }
}
