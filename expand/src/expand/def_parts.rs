use super::binder_form::BinderForm;
use crate::reader::Form;

pub(super) struct DefParts<'form> {
    pub(super) binder: &'form Form,
    pub(super) value: Option<&'form Form>,
}

impl<'form> DefParts<'form> {
    pub(super) fn of(form: &'form Form) -> Option<Self> {
        let (binder, value) = match form.as_list()? {
            [_, binder] => (binder, None),
            [_, binder, value, ..] => (binder, Some(value)),
            _ => return None,
        };
        BinderForm::of(binder).name.as_symbol()?;
        Some(Self { binder, value })
    }

    pub(super) fn names_binder(&self, binder: &Form) -> bool {
        BinderForm::of(self.binder).name.as_symbol() == BinderForm::of(binder).name.as_symbol()
    }
}
