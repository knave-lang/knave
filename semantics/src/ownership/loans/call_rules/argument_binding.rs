use crate::core::{ParsedTemplate, PlaceholderOrder, RustTemplate};
use crate::types::{Borrow, TypedArgument};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ArgumentBinding {
    Never,
    InSomeClauses,
    Always,
}

impl ArgumentBinding {
    pub fn of(template: &RustTemplate) -> Self {
        let binding = template.texts().map(|text| Self::is_done_by(text));
        let (binding, passing): (Vec<bool>, Vec<bool>) = binding.partition(|binds| *binds);
        match (binding.is_empty(), passing.is_empty()) {
            (true, _) => Self::Never,
            (false, true) => Self::Always,
            (false, false) => Self::InSomeClauses,
        }
    }

    fn is_done_by(text: &str) -> bool {
        PlaceholderOrder::may_repeat_or_reorder_in(text)
            && ParsedTemplate::parse(text)
                .is_ok_and(|parsed| PlaceholderOrder::of(&parsed).repeats_or_reorders_arguments())
    }

    pub fn is_avoided_by(template: &RustTemplate, arguments: &[TypedArgument]) -> bool {
        (template.texts())
            .filter_map(|text| ParsedTemplate::parse(text).ok())
            .any(|parsed| {
                (arguments.iter().enumerate()).any(|(position, argument)| {
                    argument.borrow == Borrow::Mutable && parsed.dereferences(position)
                })
            })
    }
}
