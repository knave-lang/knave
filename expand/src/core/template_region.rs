use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::pattern_bars::PatternBars;
use super::template_point::TemplatePoint;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TemplateRegion {
    Bracket { closer: char },
    DeferredBlock { closer: char, start: TemplatePoint },
    AsyncBlock { closer: char, start: TemplatePoint },
    ClosureHead { start: TemplatePoint },
    ClosureHeadThenMinus { start: TemplatePoint },
    ClosureResultType,
    ClosureExpression { start: TemplatePoint },
    LoopHead,
    ForPattern,
    ForIterator,
    WhileCondition { start: TemplatePoint },
    WhileLetPattern,
    WhileLetValue,
    BranchHead,
    BranchLetPattern,
    MatchHead,
    Arm(MatchArm),
    Guard(PatternBars),
}

impl TemplateRegion {
    const MINUS: Lexeme<'static> = Lexeme::Symbol('-');
    const GREATER: Lexeme<'static> = Lexeme::Symbol('>');
    const BLOCK: Lexeme<'static> = Lexeme::Symbol('{');
    const EQUALS: Lexeme<'static> = Lexeme::Symbol('=');
    const IN: Lexeme<'static> = Lexeme::Word("in");
    const LET: Lexeme<'static> = Lexeme::Word("let");

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>) -> Self {
        match self {
            Self::Arm(arm) => Self::Arm(arm.before(lexeme, trail)),
            Self::ClosureHead { start } => Self::closure_head_before(lexeme, start),
            Self::ClosureHeadThenMinus { start } => Self::closure_minus_before(lexeme, start),
            _ => self.loop_head_before(lexeme),
        }
    }

    fn closure_head_before(lexeme: Lexeme<'_>, start: TemplatePoint) -> Self {
        match lexeme {
            Self::BLOCK => Self::ClosureHead { start },
            Self::MINUS => Self::ClosureHeadThenMinus { start },
            _ => Self::ClosureExpression { start },
        }
    }

    fn closure_minus_before(lexeme: Lexeme<'_>, start: TemplatePoint) -> Self {
        match lexeme {
            Self::GREATER => Self::ClosureResultType,
            _ => Self::ClosureExpression { start },
        }
    }

    fn loop_head_before(self, lexeme: Lexeme<'_>) -> Self {
        match (self, lexeme) {
            (Self::ForPattern, Self::IN) => Self::ForIterator,
            (Self::WhileCondition { .. } | Self::WhileLetValue, Self::LET) => Self::WhileLetPattern,
            (Self::WhileLetPattern, Self::EQUALS) => Self::WhileLetValue,
            (Self::BranchHead, Self::LET) => Self::BranchLetPattern,
            (Self::BranchLetPattern, Self::EQUALS) => Self::BranchHead,
            _ => self,
        }
    }

    pub fn closes_with(self, symbol: char) -> bool {
        matches!(
            self,
            Self::Bracket { closer }
                | Self::DeferredBlock { closer, .. }
                | Self::AsyncBlock { closer, .. } if closer == symbol
        )
    }

    pub fn is_ended_by_a_block_after(self, trail: &LexemeTrail<'_>) -> bool {
        match self {
            Self::ClosureHead { .. } | Self::ClosureResultType | Self::LoopHead => true,
            _ => self.reads_a_condition() && trail.ends_operand(),
        }
    }

    pub fn is_closure_expression(self) -> bool {
        matches!(self, Self::ClosureExpression { .. })
    }

    pub fn reads_a_condition(self) -> bool {
        matches!(
            self,
            Self::ForIterator
                | Self::WhileCondition { .. }
                | Self::WhileLetValue
                | Self::BranchHead
                | Self::MatchHead
        )
    }

    pub fn unbraced_start(self) -> Option<TemplatePoint> {
        match self {
            Self::ClosureExpression { start } | Self::WhileCondition { start } => Some(start),
            _ => None,
        }
    }

    pub fn body_start(self) -> Option<TemplatePoint> {
        match self {
            Self::DeferredBlock { start, .. } | Self::AsyncBlock { start, .. } => Some(start),
            _ => self.unbraced_start(),
        }
    }
}
