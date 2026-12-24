use super::part_placement::PartPlacement;
use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::source::Span;

#[derive(Clone, Copy)]
pub struct ValueUse {
    pub binding: BindingId,
    pub taken: ValuePart,
    pub span: Span,
}

impl ValueUse {
    pub fn of_whole(binding: BindingId, span: Span) -> Self {
        Self {
            binding,
            taken: ValuePart::WHOLE,
            span,
        }
    }

    pub fn takes(taken: ValuePart, part: ValuePart) -> bool {
        PartPlacement::moving(taken, ValuePart::WHOLE)
            .placed(part)
            .is_some()
    }
}
