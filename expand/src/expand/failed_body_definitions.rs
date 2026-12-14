use super::def_parts::DefParts;
use crate::core::{BindingId, Declaration, DefinitionForm, KernelForm};
use crate::reader::Form;

#[derive(Default)]
pub(super) struct FailedBodyDefinitions {
    bindings: Vec<BindingId>,
    rejected_names: Option<Vec<Form>>,
}

impl FailedBodyDefinitions {
    pub(super) fn count(&self) -> usize {
        self.bindings.len()
    }

    pub(super) fn record(&mut self, binding: BindingId) {
        self.bindings.push(binding);
    }

    pub(super) fn take_since(&mut self, count: usize) -> Vec<BindingId> {
        self.bindings.split_off(count)
    }

    pub(super) fn open_rejections(&mut self) -> Option<Vec<Form>> {
        self.rejected_names.replace(Vec::new())
    }

    pub(super) fn close_rejections(
        &mut self,
        enclosing: Option<Vec<Form>>,
    ) -> Vec<(Form, Declaration)> {
        let rejected = std::mem::replace(&mut self.rejected_names, enclosing);
        rejected
            .expect("a body item closes the rejections it opens")
            .into_iter()
            .map(|name| (name, Declaration::Value))
            .collect()
    }

    pub(super) fn reject(&mut self, kernel: KernelForm, form: &Form) {
        let parts = DefParts::of(form);
        if let (KernelForm::Definition(DefinitionForm::Def), Some(names), Some(parts)) =
            (kernel, self.rejected_names.as_mut(), parts)
            && !names.iter().any(|name| parts.names_binder(name))
        {
            names.push(parts.binder.clone());
        }
    }
}
