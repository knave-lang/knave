use super::argument_role::ArgumentRole;
use super::fragment::{Code, Precedence};
use super::item_kind::ItemKind;
use super::plan::EmitPlan;
use super::trait_scope::TraitScope;
use crate::core::{BindingId, ModuleId};
use crate::types::{TraitMethodInfo, TypedExpr, TypedExprKind, TypedLeaf};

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
        if self.is_static(binding) {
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

    pub(super) fn trait_name(&self, method: &TraitMethodInfo) -> String {
        if self.trait_scope().includes(method.trait_binding) {
            method.rust_name.to_string()
        } else {
            self.trait_path(method)
        }
    }

    pub(super) fn trait_path(&self, method: &TraitMethodInfo) -> String {
        self.plan.trait_path(method.trait_binding, self.module)
    }

    pub(super) fn trait_scope(&self) -> TraitScope<'a> {
        self.plan.trait_scope(self.module)
    }

    pub(super) fn static_place(&self, binding: BindingId) -> Option<Code> {
        self.is_static(binding)
            .then(|| Code::atom(self.path(binding)))
    }

    fn path(&self, binding: BindingId) -> String {
        self.plan.path_to(binding, self.module)
    }

    fn is_static(&self, binding: BindingId) -> bool {
        self.plan.item(binding).map(|item| item.kind) == Some(ItemKind::Static)
    }
}
