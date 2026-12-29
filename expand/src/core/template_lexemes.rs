use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template_lexer::TemplateLexer;

pub struct TemplateLexemes<'t> {
    pub in_code: Vec<Lexeme<'t>>,
    pub quotes_an_argument: bool,
}

impl<'t> TemplateLexemes<'t> {
    pub fn of(pieces: &'t [Piece]) -> Self {
        let mut lexer = TemplateLexer::default();
        let mut quotes_an_argument = false;
        let in_code = pieces
            .iter()
            .flat_map(|piece| match piece {
                Piece::Literal(literal) => lexer.lex(literal),
                Piece::Placeholder { index, .. } if lexer.in_code() => {
                    vec![Lexeme::Argument(*index)]
                }
                Piece::Placeholder { .. } => {
                    quotes_an_argument = true;
                    Vec::new()
                }
                Piece::TypePlaceholder { name } | Piece::BinderPlaceholder { name } => {
                    vec![Lexeme::Word(name)]
                }
                Piece::TypeNamePlaceholder { name } => Self::type_name_call(name),
                Piece::FormatPlaceholder { .. } => Vec::new(),
            })
            .collect();
        Self {
            in_code,
            quotes_an_argument,
        }
    }

    fn type_name_call(parameter: &'t str) -> Vec<Lexeme<'t>> {
        vec![
            Lexeme::Word(parameter),
            Lexeme::Symbol('('),
            Lexeme::Symbol(')'),
        ]
    }
}
