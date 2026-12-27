use super::expression_tree::{TemplateExpression, TemplateLiteral};
use super::lexeme::Lexeme;
use super::template_tokens::TemplateTokens;

pub(super) struct TemplateAtoms;

impl TemplateAtoms {
    const RANGE_MARK: Lexeme<'static> = Lexeme::Symbol('.');
    const FULL_RANGE: [&'static str; 3] = ["std", "ops", "RangeFull"];

    pub(super) fn read<'t>(tokens: &mut TemplateTokens<'_, 't>) -> Option<TemplateExpression<'t>> {
        if tokens.peek(0) == Some(Self::RANGE_MARK) && tokens.peek(1) == Some(Self::RANGE_MARK) {
            tokens.advance(2);
            return Some(TemplateExpression::Path(Self::FULL_RANGE.to_vec()));
        }
        let atom = tokens.peek(0).and_then(Self::of)?;
        tokens.advance(1);
        Some(atom)
    }

    fn of(lexeme: Lexeme) -> Option<TemplateExpression> {
        match lexeme {
            Lexeme::Argument(index) => Some(TemplateExpression::Placeholder(index)),
            Lexeme::Number(text) => {
                Some(TemplateExpression::Literal(TemplateLiteral::Number(text)))
            }
            Lexeme::Text => Some(TemplateExpression::Literal(TemplateLiteral::Text)),
            Lexeme::Character => Some(TemplateExpression::Literal(TemplateLiteral::Character)),
            _ => None,
        }
    }
}
