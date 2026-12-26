use super::fragment::{Code, Precedence};
use super::item_kind::ItemKind;
use super::plan::EmitPlan;
use crate::core::{BindingId, ModuleId};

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
