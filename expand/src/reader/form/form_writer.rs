use std::rc::Rc;

use super::{Form, FormKind};
use crate::reader::ListForm;
use crate::scope::Scope;

pub struct FormWriter;

impl FormWriter {
    pub fn of(form: &Form) -> Option<Scope> {
        match form.kind() {
            FormKind::List(list) => list.writing_expansion(),
            _ => None,
        }
    }

    pub fn claim(form: &mut Form, expansion: Scope) {
        Self::update_lists(form, &|list| list.claim(expansion));
    }

    pub fn disclaim(form: &mut Form) {
        Self::update_lists(form, &ListForm::disclaim);
    }

    fn update_lists(form: &mut Form, update: &dyn Fn(&mut ListForm<Form>)) {
        if form.as_list().is_some()
            && let FormKind::List(list) = Rc::make_mut(&mut form.kind)
        {
            update(list);
            list.iter_mut()
                .for_each(|item| Self::update_lists(item, update));
        }
    }
}
