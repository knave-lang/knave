use super::expression_tree::TemplateExpression;
use super::lexeme::Lexeme;
use super::template_branches::BranchReader;
use super::template_tokens::Unsupported;

pub(super) struct TemplateExits;

impl TemplateExits {
    pub(super) const WORDS: [Lexeme<'static>; 3] = [
        Lexeme::Word("return"),
        Lexeme::Word("break"),
        Lexeme::Word("continue"),
    ];
    pub(super) const PROPAGATION: Lexeme<'static> = Lexeme::Symbol('?');
    const ENDS: [Lexeme<'static>; 5] = [
        Lexeme::Symbol(')'),
        Lexeme::Symbol(']'),
        Lexeme::Symbol('}'),
        Lexeme::Symbol(','),
        Lexeme::Symbol(';'),
    ];

    pub(super) fn read<'l, 't: 'l>(
        reader: &mut impl BranchReader<'l, 't>,
    ) -> Result<TemplateExpression<'t>, Unsupported> {
        reader.tokens().advance(1);
        let ends = (reader.tokens().peek(0)).is_none_or(|lexeme| Self::ENDS.contains(&lexeme));
        let carried = if ends {
            None
        } else {
            Some(Box::new(reader.expression()?))
        };
        Ok(TemplateExpression::Exit(carried))
    }
}
