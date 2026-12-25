use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;

pub struct TemplateCode<'t> {
    lexemes: Vec<Lexeme<'t>>,
}

impl<'t> TemplateCode<'t> {
    const ATTRIBUTE_MARK: Lexeme<'static> = Lexeme::Symbol('#');
    const MEMBER_MARK: Lexeme<'static> = Lexeme::Symbol('.');
    const MACRO_MARK: Lexeme<'static> = Lexeme::Symbol('!');
    const BAR: Lexeme<'static> = Lexeme::Symbol('|');
    const BINDING_WORDS: [&'static str; 7] =
        ["const", "fn", "for", "let", "match", "static", "use"];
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

    pub fn evaluates(&self, argument: usize) -> bool {
        self.contains(Lexeme::Argument(argument))
            && !self.contains(Self::ATTRIBUTE_MARK)
            && !self.calls_another_macro()
    }

    pub fn names(&self, is_sought: impl Fn(&str) -> bool) -> bool {
        let sought = |lexeme: &Lexeme| matches!(lexeme, Lexeme::Word(word) if is_sought(word));
        self.lexemes.first().is_some_and(sought)
            || (self.lexemes.windows(2))
                .any(|pair| sought(&pair[1]) && pair[0] != Self::MEMBER_MARK)
    }

    pub fn binds_a_name(&self) -> bool {
        self.names(|word| Self::BINDING_WORDS.contains(&word)) || self.has_a_lone_bar()
    }

    fn has_a_lone_bar(&self) -> bool {
        (self.lexemes.chunk_by(PartialEq::eq)).any(|run| *run == [Self::BAR])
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

#[cfg(test)]
mod tests {
    use super::TemplateCode;
    use crate::core::ParsedTemplate;

    struct CodeFixture;

    impl CodeFixture {
        fn evaluates_its_argument(text: &str) -> bool {
            TemplateCode::of(&Self::parsed(text)).evaluates(0)
        }

        fn names_year(text: &str) -> bool {
            TemplateCode::of(&Self::parsed(text)).names(|word| word == "year")
        }

        fn binds_a_name(text: &str) -> bool {
            TemplateCode::of(&Self::parsed(text)).binds_a_name()
        }

        fn parsed(text: &str) -> ParsedTemplate {
            ParsedTemplate::parse(text).expect("a valid template")
        }
    }

    #[test]
    fn evaluates_an_argument_written_as_code() {
        for text in [
            "{0}",
            "{{ let a = {0}; a }}",
            "println!(\"{{}}\", {0})",
            "vec![{0}]",
            "{0} != (1)",
        ] {
            assert!(CodeFixture::evaluates_its_argument(text), "{text}");
        }
    }

    #[test]
    fn evaluates_no_argument_that_rust_can_discard() {
        for text in [
            "7",
            "{{ /* {0} */ 5 }}",
            "{{ // {0}\n 5 }}",
            "\"{0}\".len()",
            "stringify!({0}).len()",
            "stringify![{0}].len()",
            "stringify!{{{0}}}.len()",
            "{{ #[cfg(any())] let _ = {0}; 5 }}",
        ] {
            assert!(!CodeFixture::evaluates_its_argument(text), "{text}");
        }
    }

    #[test]
    fn binds_a_name_in_a_statement_a_pattern_or_a_closure() {
        for text in [
            "{{ let item = 5; {0} }}",
            "match {0} {{ item => item }}",
            "{{ for item in 0..5 {{}} {0} }}",
            "{0}.map(|item| item)",
        ] {
            assert!(CodeFixture::binds_a_name(text), "{text}");
        }
        for text in [
            "{0} || {1}",
            "(|| {0})()",
            "{0}.max(item)",
            "{0}.match_indices(item)",
        ] {
            assert!(!CodeFixture::binds_a_name(text), "{text}");
        }
    }

    #[test]
    fn names_a_variable_and_no_member() {
        assert!(CodeFixture::names_year("year + {0}"));
        assert!(CodeFixture::names_year("{{ let year = 5; {0} }}"));
        assert!(!CodeFixture::names_year("{0}.year()"));
        assert!(!CodeFixture::names_year("{0} + years"));
    }
}
