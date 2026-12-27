use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;

pub struct TemplateCode<'t> {
    lexemes: Vec<Lexeme<'t>>,
}

impl<'t> TemplateCode<'t> {
    const BLOCK: Lexeme<'static> = Lexeme::Symbol('{');
    const CLOSURE_BAR: Lexeme<'static> = Lexeme::Symbol('|');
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
        self.contains(Lexeme::Argument(argument)) && self.keeps_each_argument()
    }

    pub(super) fn keeps_each_argument(&self) -> bool {
        !self.contains(Self::BLOCK)
            && !self.contains(Self::CLOSURE_BAR)
            && !self.calls_another_macro()
    }

    fn contains(&self, lexeme: Lexeme) -> bool {
        self.lexemes.contains(&lexeme)
    }

    fn calls_another_macro(&self) -> bool {
        self.lexemes.windows(3).any(|call| {
            matches!(call, [Lexeme::Word(name), mark, opener]
                if *mark == Self::MACRO_MARK
                    && Self::MACRO_OPENERS.contains(opener)
                    && !Self::MACROS_THAT_EVALUATE_EACH_ARGUMENT.contains(name))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::TemplateCode;
    use crate::core::ParsedTemplate;

    struct CodeFixture;

    impl CodeFixture {
        fn surely_writes(text: &str, argument: usize) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            TemplateCode::of(&template).surely_writes(argument)
        }
    }

    #[test]
    fn surely_writes_each_argument_of_one_expression() {
        for text in ["({0}, {1})", "{0}.unwrap_or({1})", "vec![{0}, {1}]"] {
            assert!(CodeFixture::surely_writes(text, 0), "{text}");
            assert!(CodeFixture::surely_writes(text, 1), "{text}");
        }
    }

    #[test]
    fn writes_no_argument_that_the_code_leaves_out() {
        for text in ["7", "{1}", "f(/* {0} */ 5)", "\"{0}\".len()"] {
            assert!(!CodeFixture::surely_writes(text, 0), "{text}");
        }
    }

    #[test]
    fn doubts_an_argument_beside_a_block_a_closure_or_another_macro() {
        for text in [
            "{{ let item = 5; {0} }}",
            "{0}.map(|item| item)",
            "stringify!({0})",
            "stringify![{0}]",
            "stringify!{{{0}}}",
        ] {
            assert!(!CodeFixture::surely_writes(text, 0), "{text}");
        }
    }
}
