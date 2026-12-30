use crate::core::{ParsedTemplate, VectorTemplate};
use crate::emit::constructor_template::ConstructorTemplate;

pub(super) enum HolderTemplate<'t> {
    Vector,
    Tuple(ConstructorTemplate<'t>),
}

impl<'t> HolderTemplate<'t> {
    pub(super) fn of(text: &'t str) -> Option<Self> {
        let parsed = ParsedTemplate::parse(text).ok()?;
        let operation = parsed.operation();
        let expression = operation.expression().ok()?;
        if VectorTemplate::lists_only_arguments(expression) {
            Some(Self::Vector)
        } else {
            ConstructorTemplate::of_tuple(text, expression).map(Self::Tuple)
        }
    }
}
