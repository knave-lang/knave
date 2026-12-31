use std::rc::Rc;

use super::form_table::FormTable;
use crate::reader::Form;

pub struct ReadBackDefinition {
    pub name: Rc<str>,
    pub form: Form,
    pub table: FormTable,
}
