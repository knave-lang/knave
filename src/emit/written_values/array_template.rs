use crate::core::{ParsedTemplate, RustTemplate, VectorTemplate};

pub(in crate::emit) struct ArrayTemplate;

impl ArrayTemplate {
    pub(in crate::emit) fn is_written_in(template: &RustTemplate) -> bool {
        ParsedTemplate::parse(&template.template).is_ok_and(|parsed| {
            let operation = parsed.operation();
            (operation.expression()).is_ok_and(VectorTemplate::lists_only_arguments)
        })
    }
}
