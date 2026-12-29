use crate::core::{ParsedTemplate, PlaceholderOrder, RustTemplate};
use crate::types::{Borrow, TypedArgument, TypedExprKind};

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
        ParsedTemplate::parse(text)
            .is_ok_and(|parsed| PlaceholderOrder::of(&parsed).repeats_or_reorders_arguments())
    }

    pub fn is_possible_with(arguments: &[TypedArgument]) -> bool {
        !arguments.iter().any(|argument| {
            argument.borrow == Borrow::Mutable
                || matches!(argument.value.kind, TypedExprKind::Fn(_))
        })
    }
}
