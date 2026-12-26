use super::lexeme::Lexeme;
use super::piece::Piece;
use super::plain_code::PlainCode;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;

pub struct TemplateCode<'t> {
    lexemes: Vec<Lexeme<'t>>,
}

impl<'t> TemplateCode<'t> {
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const MACRO_OPENERS: [Lexeme<'static>; 3] = [
        Lexeme::Symbol('('),
        Lexeme::Symbol('['),
        Lexeme::Symbol('{'),
    ];
    const MACROS_THAT_EVALUATE_EACH_ARGUMENT: [&'static str; 8] = [
        "eprint", "eprintln", "format", "print", "println", "vec", "write", "writeln",
    ];

    pub fn of(template: &'t ParsedTemplate) -> Self {
        let mut lexer = TemplateLexer::default();
        let lexemes = (template.pieces().iter())
            .flat_map(|piece| match piece {
                Piece::Literal(literal) => lexer.lex(literal),
                Piece::Placeholder { index, .. } if lexer.in_code() => {
                    vec![Lexeme::Argument(*index)]
                }
                _ => Vec::new(),
            })
            .collect();
        Self { lexemes }
    }

    pub fn surely_writes(&self, argument: usize) -> bool {
        !self.calls_another_macro() && PlainCode::new(&self.lexemes).writes_as_a_value(argument)
    }

    pub(super) fn contains(&self, lexeme: Lexeme) -> bool {
        self.lexemes.contains(&lexeme)
    }

    pub(super) fn calls_another_macro(&self) -> bool {
        self.lexemes.windows(3).any(|call| {
            matches!(call, [Lexeme::Word(name), mark, opener]
                if *mark == Self::MACRO_MARK
                    && Self::MACRO_OPENERS.contains(opener)
                    && !Self::MACROS_THAT_EVALUATE_EACH_ARGUMENT.contains(name))
        })
    }
}
