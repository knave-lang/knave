use super::def_parts::DefParts;
use crate::core::{DefinitionForm, KernelForm};
use crate::reader::Form;

#[derive(Clone, Default)]
pub(super) struct RejectedDefinitions {
    names: Option<Vec<Form>>,
}

impl RejectedDefinitions {
    pub(super) fn open(&mut self) -> Option<Vec<Form>> {
        self.names.replace(Vec::new())
    }

    pub(super) fn close(&mut self, enclosing: Option<Vec<Form>>) -> Vec<Form> {
        std::mem::replace(&mut self.names, enclosing)
            .expect("a body item closes the rejections it opens")
    }

    pub(super) fn record_rejected(&mut self, kernel: KernelForm, form: &Form) {
        let parts = DefParts::of(form);
        if let (KernelForm::Definition(DefinitionForm::Def), Some(names), Some(parts)) =
            (kernel, self.names.as_mut(), parts)
            && !names.iter().any(|name| parts.names_binder(name))
        {
            names.push(parts.binder.clone());
        }
    }
}
