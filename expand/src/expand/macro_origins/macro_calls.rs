use std::rc::Rc;

use super::{FormWriters, ReceivedForms};
use crate::expand::macro_call_lookup::MacroCallLookup;

#[derive(Clone)]
pub struct MacroCalls {
    pub origins: Rc<dyn MacroCallLookup>,
    pub form_writers: FormWriters,
    pub received_forms: ReceivedForms,
}
