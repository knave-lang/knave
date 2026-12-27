use super::argument_role::ArgumentRole;
use super::fragment::{Code, Precedence};
use super::item_kind::ItemKind;
use super::plan::EmitPlan;
use super::trait_paths::TraitPaths;
use super::type_parameters::TypeParameters;
use crate::core::{BindingId, ModuleId};
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

pub(super) struct GlobalPaths<'a> {
    plan: &'a EmitPlan<'a>,
    module: ModuleId,
}

impl<'a> GlobalPaths<'a> {
    pub(super) fn new(plan: &'a EmitPlan<'a>, module: ModuleId) -> Self {
        Self { plan, module }
    }

    pub(super) fn value(&self, binding: BindingId) -> Code {
        let path = self.path(binding);
        if Self::is_static(self.plan, binding) {
            Code::with(format!("*{path}"), Precedence::Prefix)
        } else {
            Code::atom(path)
        }
    }

    pub(super) fn static_receiver(&self, value: &TypedExpr, role: ArgumentRole) -> Option<Code> {
        match value.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) if role.dereferences_a_static() => {
                self.static_place(binding)
            }
            _ => None,
        }
    }

    pub(super) fn traits(&self, type_parameters: TypeParameters<'a>) -> TraitPaths<'a> {
        TraitPaths::new(self.plan, self.module, type_parameters)
    }

    pub(super) fn static_place(&self, binding: BindingId) -> Option<Code> {
        Self::is_static(self.plan, binding).then(|| Code::atom(self.path(binding)))
    }

    fn path(&self, binding: BindingId) -> String {
        self.plan.path_to(binding, self.module)
    }

    pub(super) fn is_static(plan: &EmitPlan, binding: BindingId) -> bool {
        plan.item(binding).map(|item| item.kind) == Some(ItemKind::Static)
    }
}
