use super::body_shape::BodyShape;
use super::leading_block::LeadingBlock;
use super::lexeme::Lexeme;
use super::lexeme_trail::LexemeTrail;
use super::template_point::TemplatePoint;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct UnbracedBody {
    start: TemplatePoint,
    leading_block: LeadingBlock,
}

impl UnbracedBody {
    pub fn new(start: TemplatePoint) -> Self {
        Self {
            start,
            leading_block: LeadingBlock::STATEMENT_START,
        }
    }

    pub fn start(self) -> TemplatePoint {
        self.start
    }

    pub fn before(self, lexeme: Lexeme<'_>, trail: &LexemeTrail<'_>, end: TemplatePoint) -> Self {
        Self {
            leading_block: self.leading_block.before(lexeme, trail, end),
            ..self
        }
    }

    pub fn is_one_block(self, end: TemplatePoint) -> bool {
        self.leading_block.is_whole_before(end)
    }

    pub fn shape_at(self, end: TemplatePoint) -> BodyShape {
        if self.leading_block.is_continued_before(end) {
            BodyShape::ContinuedBlock { end }
        } else {
            BodyShape::Expression { end }
        }
    }
}
