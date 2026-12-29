use std::rc::Rc;

use super::FormWriters;
use crate::expand::macro_call_lookup::MacroCallLookup;

pub struct MacroCalls {
    pub origins: Rc<dyn MacroCallLookup>,
    pub form_writers: FormWriters,
}
