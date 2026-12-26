#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RegionForm {
    Group,
    Closure,
    ClosureHead,
    ClosureExpression,
    RightSide,
    NotRun,
    Loop,
    LoopThatMayNotRun,
    Branch,
    LastBranch,
    Pattern,
    Arm,
    ArmBlock,
    Macro { arguments_left: usize },
    Head(Head),
    Exit(Exit),
    Leaving,
}

impl RegionForm {
    pub fn defers(self) -> bool {
        matches!(
            self,
            Self::Closure
                | Self::ClosureHead
                | Self::ClosureExpression
                | Self::Loop
                | Self::LoopThatMayNotRun
                | Self::Head(Head::While)
        )
    }

    pub fn after_a_macro_argument(self) -> Self {
        match self {
            Self::Macro { arguments_left } => Self::Macro {
                arguments_left: arguments_left.saturating_sub(1),
            },
            form => form,
        }
    }

    pub fn is_a_loop(self) -> bool {
        matches!(self, Self::Loop | Self::LoopThatMayNotRun)
    }

    pub fn ends_with_its_expression(self) -> bool {
        matches!(
            self,
            Self::ClosureExpression | Self::RightSide | Self::Exit(_)
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Exit {
    EndOf(usize),
    Nowhere,
    OutsideTheText,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Head {
    Else,
    If,
    Loop,
    LoopOverItems,
    Match,
    NotRun,
    While,
}

impl Head {
    const WORDS: [(&'static str, Self); 8] = [
        ("async", Self::NotRun),
        ("else", Self::Else),
        ("fn", Self::NotRun),
        ("for", Self::LoopOverItems),
        ("if", Self::If),
        ("loop", Self::Loop),
        ("match", Self::Match),
        ("while", Self::While),
    ];

    pub fn named(word: &str) -> Option<Self> {
        (Self::WORDS.iter())
            .find(|(named, _)| *named == word)
            .map(|(_, head)| *head)
    }

    pub fn body(self) -> RegionForm {
        match self {
            Self::Else => RegionForm::LastBranch,
            Self::If => RegionForm::Branch,
            Self::Loop => RegionForm::Loop,
            Self::LoopOverItems | Self::While => RegionForm::LoopThatMayNotRun,
            Self::Match => RegionForm::Pattern,
            Self::NotRun => RegionForm::NotRun,
        }
    }
}
