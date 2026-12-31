use crate::core::{DefinitionForm, KernelForm, ModulePath};
use crate::reader::Form;
use crate::source::Span;

pub struct UseForm {
    pub module: ModulePath,
    pub path_span: Span,
}

impl UseForm {
    pub fn of(form: &Form) -> Option<Self> {
        let [head, path, ..] = form.as_list()? else {
            return None;
        };
        let use_form = KernelForm::Definition(DefinitionForm::Use).name();
        (head.as_symbol()?.name() == use_form).then_some(())?;
        Some(Self {
            module: ModulePath::new(path.as_symbol()?.name()),
            path_span: path.span(),
        })
    }
}
