mod named_macros;

use super::lexeme::Lexeme;
use super::piece::Piece;
use super::template::ParsedTemplate;
use super::template_lexer::TemplateLexer;
use super::template_tokens::TemplateTokens;
use named_macros::NamedMacros;

pub struct TemplateCode<'t> {
    lexemes: Vec<Lexeme<'t>>,
}

impl<'t> TemplateCode<'t> {
    const REFERENCE: Lexeme<'static> = Lexeme::Symbol('&');
    const LIFETIME_MARK: Lexeme<'static> = Lexeme::Symbol('\'');
    const STATIC_LIFETIME: Lexeme<'static> = Lexeme::Word("static");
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

    pub fn names_a_borrow(&self) -> bool {
        (0..self.lexemes.len()).any(|position| {
            let next = self.lexemes.get(position + 1);
            match self.lexemes[position] {
                Self::REFERENCE => next != Some(&Self::LIFETIME_MARK),
                Self::LIFETIME_MARK => next != Some(&Self::STATIC_LIFETIME),
                _ => false,
            }
        })
    }

    pub fn is_one_block(&self) -> bool {
        let mut tokens = TemplateTokens::new(&self.lexemes);
        tokens.peek(0) == Some(Self::BLOCK)
            && tokens.skip_group().is_ok()
            && tokens.peek(0).is_none()
    }

    pub fn may_call_an_unknown_macro(&self) -> bool {
        self.calls_another_macro() || NamedMacros::new(&self.lexemes).may_be_others()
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

        fn names_a_borrow(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            TemplateCode::of(&template).names_a_borrow()
        }

        fn may_call_an_unknown_macro(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            TemplateCode::of(&template).may_call_an_unknown_macro()
        }
    }

    #[test]
    fn a_reference_or_a_lifetime_that_is_not_static_names_a_borrow() {
        for text in [
            "&str",
            "Vec<&{0}>",
            "Ref<'_, i64>",
            "(&'a str, i64)",
            "&&'static str",
        ] {
            assert!(CodeFixture::names_a_borrow(text), "{text}");
        }
    }

    #[test]
    fn a_static_lifetime_and_a_type_without_a_lifetime_name_no_borrow() {
        for text in [
            "std::fs::File",
            "&'static str",
            "MutexGuard<'static, {0}>",
            "*const u8",
        ] {
            assert!(!CodeFixture::names_a_borrow(text), "{text}");
        }
    }

    #[test]
    fn a_path_that_starts_in_a_standard_crate_calls_a_known_macro() {
        for text in [
            "vec![{0}]",
            "std::vec![{0}]",
            "::std::vec![{0}]",
            "{0} == ::std::vec![1]",
            "{0} == std::vec![1]",
            "std::i64::MAX != {0}",
            "glue::shown({0})",
        ] {
            assert!(!CodeFixture::may_call_an_unknown_macro(text), "{text}");
        }
    }

    #[test]
    fn a_path_that_starts_in_another_crate_may_call_an_unknown_macro() {
        for text in [
            "glue::vec![{0}]",
            "glue::std::vec![{0}]",
            "::glue::std::vec![{0}]",
            "glue::inner::std::vec![{0}]",
            "{0}::std::vec![1]",
            "{0} == ::vec![1]",
        ] {
            assert!(CodeFixture::may_call_an_unknown_macro(text), "{text}");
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
