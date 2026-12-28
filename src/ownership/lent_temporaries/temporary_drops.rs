use crate::types::{Type, TypedMatch, TypedPattern, TypedProgram};

#[derive(Clone, Copy)]
pub(super) struct TemporaryDrops {
    in_templates: TemplateDrop,
    in_blocks: BlockDrop,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TemplateDrop {
    BeforeTheResult,
    AfterTheResult,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockDrop {
    BeforeTheResult,
    AfterTheResult,
    AfterACopyIsRead,
}

#[derive(Clone, Copy)]
pub(super) enum WalkStep {
    IntoABoundValue,
    IntoAChosenValue,
    IntoAReadPlace,
}

impl TemporaryDrops {
    pub(super) const IN_ONE_TEMPLATE: Self = Self {
        in_templates: TemplateDrop::BeforeTheResult,
        in_blocks: BlockDrop::AfterTheResult,
    };

    pub(super) fn beside(result: &Type, program: &TypedProgram) -> Self {
        if program.type_holds_borrow(result) {
            Self::IN_ONE_TEMPLATE.after(WalkStep::IntoABoundValue)
        } else {
            Self::IN_ONE_TEMPLATE
        }
    }

    pub(super) fn after(self, step: WalkStep) -> Self {
        match step {
            WalkStep::IntoABoundValue => Self {
                in_templates: TemplateDrop::AfterTheResult,
                ..self
            },
            WalkStep::IntoAChosenValue => self.unless_a_copy_is_read(BlockDrop::BeforeTheResult),
            WalkStep::IntoAReadPlace => Self {
                in_blocks: BlockDrop::AfterACopyIsRead,
                ..self
            },
        }
    }

    pub(super) fn within_the_head_of(self, matched: &TypedMatch, program: &TypedProgram) -> Self {
        if TypedPattern::sole_sure_arm(matched, program).is_some() {
            self
        } else {
            self.unless_a_copy_is_read(BlockDrop::AfterTheResult)
        }
    }

    fn unless_a_copy_is_read(self, in_blocks: BlockDrop) -> Self {
        if self.follow_a_copy() {
            self
        } else {
            Self { in_blocks, ..self }
        }
    }

    pub(super) fn follow_a_copy(self) -> bool {
        self.in_blocks == BlockDrop::AfterACopyIsRead
    }

    pub(super) fn end_with_the_template(self) -> bool {
        self.in_templates == TemplateDrop::BeforeTheResult
    }

    pub(super) fn end_with_the_block(self) -> bool {
        self.in_blocks == BlockDrop::BeforeTheResult
    }
}
