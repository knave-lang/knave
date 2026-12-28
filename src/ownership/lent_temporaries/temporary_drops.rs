use crate::types::{Type, TypedExpr, TypedExprKind, TypedMatch, TypedPattern, TypedProgram};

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
    AfterAValueIsCopied,
    AfterABoundValueIsCopied,
}

impl BlockDrop {
    fn of_a_bound_value(self) -> Self {
        match self {
            Self::AfterAValueIsCopied => Self::AfterABoundValueIsCopied,
            _ => self,
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum WalkStep {
    IntoABoundValue,
    IntoAChosenValue,
    IntoALoopResult,
    IntoAReadPlace,
    IntoACopiedValue,
}

impl WalkStep {
    pub(super) fn choosing_in(value: &TypedExpr) -> Self {
        match value.kind {
            TypedExprKind::Call(..) => Self::IntoALoopResult,
            _ => Self::IntoAChosenValue,
        }
    }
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
                in_blocks: self.in_blocks.of_a_bound_value(),
            },
            WalkStep::IntoAChosenValue if self.in_blocks == BlockDrop::AfterABoundValueIsCopied => {
                self
            }
            WalkStep::IntoAChosenValue | WalkStep::IntoALoopResult => {
                self.unless_a_copy_is_read(BlockDrop::BeforeTheResult)
            }
            WalkStep::IntoACopiedValue => {
                self.unless_a_copy_is_read(BlockDrop::AfterAValueIsCopied)
            }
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
        match self.in_blocks {
            BlockDrop::AfterACopyIsRead => self,
            _ => Self { in_blocks, ..self },
        }
    }

    pub(super) fn follow_a_copy(self) -> bool {
        self.in_blocks == BlockDrop::AfterACopyIsRead
    }

    pub(super) fn drop_around_a_copied_item(self) -> bool {
        !matches!(
            self.in_blocks,
            BlockDrop::AfterACopyIsRead | BlockDrop::AfterABoundValueIsCopied
        )
    }

    pub(super) fn end_with_the_template(self) -> bool {
        self.in_templates == TemplateDrop::BeforeTheResult
    }

    pub(super) fn end_with_the_block(self) -> bool {
        self.in_blocks == BlockDrop::BeforeTheResult
    }
}
