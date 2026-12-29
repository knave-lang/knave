use super::body_shape::BodyShape;
use super::leading_block::LeadingBlock;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::match_arm::MatchArm;
use super::pattern_bars::PatternBars;
use super::template_point::TemplatePoint;
use super::unbraced_body::UnbracedBody;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum TemplateRegion {
    Bracket {
        closer: char,
    },
    DeferredBlock {
        closer: char,
        start: TemplatePoint,
    },
    AsyncBlock {
        closer: char,
        start: TemplatePoint,
    },
    Statement(LeadingBlock),
    ClosureParameters,
    ClosureHead(UnbracedBody),
    ClosureHeadThenMinus(UnbracedBody),
    ClosureResultType,
    ClosureBlock {
        body: UnbracedBody,
        inside: TemplatePoint,
    },
    ClosureExpression(UnbracedBody),
    LoopHead,
    ForPattern,
    ForIterator,
    WhileCondition(UnbracedBody),
    WhileLetPattern {
        start: TemplatePoint,
    },
    WhileLetValue {
        start: TemplatePoint,
    },
    LetLoop {
        start: TemplatePoint,
    },
    BranchHead,
    BranchLetPattern,
    MatchHead,
    Arm(MatchArm),
    Guard {
        bars: PatternBars,
        body: UnbracedBody,
    },
    LetGuard {
        bars: PatternBars,
        start: TemplatePoint,
    },
}

impl TemplateRegion {
    const MINUS: Lexeme<'static> = Lexeme::Symbol('-');
    const GREATER: Lexeme<'static> = Lexeme::Symbol('>');
    const BLOCK: Lexeme<'static> = Lexeme::Symbol('{');
    const EQUALS: Lexeme<'static> = Lexeme::Symbol('=');
    const IN: Lexeme<'static> = Lexeme::Word("in");
    const LET: Lexeme<'static> = Lexeme::Word("let");

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>, end: TemplatePoint) -> Self {
        let advance = |body: UnbracedBody| body.before(lexeme, trail, end);
        match self {
            Self::Arm(arm) => Self::Arm(arm.before(lexeme, trail, end)),
            Self::Statement(statement) => Self::Statement(statement.before(lexeme, trail, end)),
            Self::ClosureHead(body) => Self::closure_head_before(lexeme, advance(body), end),
            Self::ClosureHeadThenMinus(body) => Self::closure_minus_before(lexeme, body),
            Self::WhileCondition(body) => Self::while_condition_before(lexeme, advance(body)),
            Self::Guard { bars, body } => Self::guard_before(lexeme, bars, advance(body)),
            _ => self.closure_body_before(advance).head_before(lexeme),
        }
    }

    fn closure_body_before(self, advance: impl FnOnce(UnbracedBody) -> UnbracedBody) -> Self {
        match self {
            Self::ClosureBlock { body, inside } => Self::ClosureBlock {
                body: advance(body),
                inside,
            },
            Self::ClosureExpression(body) => Self::ClosureExpression(advance(body)),
            _ => self,
        }
    }

    fn closure_head_before(lexeme: Lexeme<'_>, body: UnbracedBody, inside: TemplatePoint) -> Self {
        match lexeme {
            Self::BLOCK => Self::ClosureBlock { body, inside },
            Self::MINUS => Self::ClosureHeadThenMinus(body),
            _ => Self::ClosureExpression(body),
        }
    }

    fn closure_minus_before(lexeme: Lexeme<'_>, body: UnbracedBody) -> Self {
        match lexeme {
            Self::GREATER => Self::ClosureResultType,
            _ => Self::ClosureExpression(body),
        }
    }

    fn while_condition_before(lexeme: Lexeme<'_>, body: UnbracedBody) -> Self {
        match lexeme {
            Self::LET => Self::WhileLetPattern {
                start: body.start(),
            },
            _ => Self::WhileCondition(body),
        }
    }

    fn guard_before(lexeme: Lexeme<'_>, bars: PatternBars, body: UnbracedBody) -> Self {
        match lexeme {
            Self::LET => Self::LetGuard {
                bars,
                start: body.start(),
            },
            _ => Self::Guard { bars, body },
        }
    }

    fn head_before(self, lexeme: Lexeme<'_>) -> Self {
        match (self, lexeme) {
            (Self::ForPattern, Self::IN) => Self::ForIterator,
            (Self::WhileLetValue { start }, Self::LET) => Self::WhileLetPattern { start },
            (Self::WhileLetPattern { start }, Self::EQUALS) => Self::WhileLetValue { start },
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
            Self::ClosureResultType | Self::LoopHead => true,
            _ => self.reads_a_condition() && trail.ends_a_head(),
        }
    }

    pub fn is_closure_expression(self) -> bool {
        matches!(self, Self::ClosureExpression(_) | Self::ClosureBlock { .. })
    }

    pub fn reads_a_condition(self) -> bool {
        matches!(
            self,
            Self::ForIterator
                | Self::WhileCondition(_)
                | Self::WhileLetValue { .. }
                | Self::BranchHead
                | Self::MatchHead
        )
    }

    pub fn body_start(self) -> Option<TemplatePoint> {
        match self {
            Self::DeferredBlock { start, .. }
            | Self::AsyncBlock { start, .. }
            | Self::WhileLetValue { start }
            | Self::LetGuard { start, .. } => Some(start),
            Self::ClosureExpression(body)
            | Self::ClosureBlock { body, .. }
            | Self::WhileCondition(body)
            | Self::Guard { body, .. } => Some(body.start()),
            _ => None,
        }
    }

    pub fn body_at(self, end: TemplatePoint) -> Option<(TemplatePoint, BodyShape)> {
        match self {
            Self::ClosureBlock { body, inside } if body.is_one_block(end) => {
                Some((body.start(), BodyShape::Block { start: inside }))
            }
            Self::ClosureExpression(body)
            | Self::ClosureBlock { body, .. }
            | Self::WhileCondition(body)
            | Self::Guard { body, .. } => Some((body.start(), body.shape_at(end))),
            Self::LetLoop { start } => Some((start, BodyShape::LetLoop { end })),
            Self::LetGuard { start, .. } => Some((start, BodyShape::LetGuard)),
            _ => None,
        }
    }
}
