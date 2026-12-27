use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::source::Span;

#[derive(Default)]
pub struct MacroFacts {
    program_templates: FxHashSet<Span>,
    field_readers: FxHashMap<Span, Rc<str>>,
}

impl MacroFacts {
    pub(in crate::types) fn record_program_template(&mut self, template: Span) {
        self.program_templates.insert(template);
    }

    pub(in crate::types) fn record_field_reader(&mut self, field_read: Span, macro_name: Rc<str>) {
        self.field_readers.insert(field_read, macro_name);
    }

    pub fn is_template_of_the_program(&self, template: Span) -> bool {
        self.program_templates.contains(&template)
    }

    pub fn field_reader(&self, field_read: Span) -> Option<&Rc<str>> {
        self.field_readers.get(&field_read)
    }
}
