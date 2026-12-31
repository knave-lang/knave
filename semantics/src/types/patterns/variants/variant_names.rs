use std::rc::Rc;

use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::declarations::EnumDefinition;
use crate::types::problems::TypeProblems;

pub(in crate::types) struct VariantNames {
    names: Vec<Rc<str>>,
}

impl VariantNames {
    pub(in crate::types) fn of(definition: &EnumDefinition) -> Self {
        let names = definition
            .variants
            .iter()
            .map(|variant| variant.name.clone())
            .collect();
        Self { names }
    }

    pub(in crate::types) fn index_of(&self, name: &str) -> Option<usize> {
        self.names.iter().position(|known| known.as_ref() == name)
    }

    pub(in crate::types) fn unknown(&self, name: &str, enum_name: &str, span: Span) -> Diagnostic {
        TypeProblems::unknown_variant(enum_name, name, &self.names, span)
    }
}
