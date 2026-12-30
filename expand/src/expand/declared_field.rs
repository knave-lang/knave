use std::rc::Rc;

use crate::core::Keyword;
use crate::reader::Form;

pub(super) struct DeclaredField;

impl DeclaredField {
    pub(super) fn name_in(field: &Form) -> Option<Rc<str>> {
        let name = field.as_list()?.first()?.as_symbol()?.name();
        Some(Keyword::field_name(name).unwrap_or(name).into())
    }
}
