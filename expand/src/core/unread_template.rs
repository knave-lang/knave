use super::lexeme::Lexeme;
use super::macro_arguments::MacroArguments;
use super::template_exits::TemplateExits;
use super::template_paths::{NamedValue, TemplatePaths};
use super::template_tokens::TemplateTokens;

pub(super) struct UnreadTemplate<'l, 't> {
    lexemes: &'l [Lexeme<'t>],
}

impl<'l, 't> UnreadTemplate<'l, 't> {
    const SKIPPING_WORDS: [Lexeme<'static>; 8] = [
        Lexeme::Word("if"),
        Lexeme::Word("else"),
        Lexeme::Word("match"),
        Lexeme::Word("for"),
        Lexeme::Word("while"),
        Lexeme::Word("loop"),
        Lexeme::Word("async"),
        Lexeme::Word("fn"),
    ];
    const BAR: Lexeme<'static> = Lexeme::Symbol('|');
    const SHORT_CIRCUITS: [[Lexeme<'static>; 2]; 2] =
        [[Lexeme::Symbol('&'), Lexeme::Symbol('&')], [Self::BAR; 2]];
    const CAPTURING: Lexeme<'static> = Lexeme::Word("move");
    const VALUE_ENDS: [Lexeme<'static>; 2] = [Lexeme::Symbol(')'), Lexeme::Symbol(']')];

    pub(super) fn new(lexemes: &'l [Lexeme<'t>]) -> Self {
        Self { lexemes }
    }

    pub(super) fn arguments(&self) -> Vec<usize> {
        (self.lexemes.iter())
            .filter_map(|lexeme| match lexeme {
                Lexeme::Argument(position) => Some(*position),
                _ => None,
            })
            .collect()
    }

    pub(super) fn may_skip_an_argument(&self) -> bool {
        self.holds_a_word_that_skips()
            || self.short_circuits()
            || self.opens_a_closure()
            || self.calls_an_unknown_macro()
    }

    fn holds_a_word_that_skips(&self) -> bool {
        self.lexemes.iter().any(|lexeme| {
            Self::SKIPPING_WORDS.contains(lexeme)
                || TemplateExits::WORDS.contains(lexeme)
                || *lexeme == TemplateExits::PROPAGATION
        })
    }

    fn short_circuits(&self) -> bool {
        (self.lexemes.windows(2))
            .any(|pair| Self::SHORT_CIRCUITS.iter().any(|operator| pair == operator))
    }

    fn opens_a_closure(&self) -> bool {
        self.lexemes.first() == Some(&Self::BAR)
            || (self.lexemes.windows(2))
                .any(|pair| pair[1] == Self::BAR && !Self::ends_a_value(pair[0]))
    }

    fn ends_a_value(lexeme: Lexeme) -> bool {
        match lexeme {
            Lexeme::Symbol(_) => Self::VALUE_ENDS.contains(&lexeme),
            _ => lexeme != Self::CAPTURING,
        }
    }

    fn calls_an_unknown_macro(&self) -> bool {
        (0..self.lexemes.len()).any(|start| {
            let mut tokens = TemplateTokens::new(&self.lexemes[start..]);
            match TemplatePaths::named_value(&mut tokens) {
                Ok(NamedValue::Macro(path)) => !MacroArguments::evaluates_each(&path),
                _ => false,
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::UnreadTemplate;
    use crate::core::template_lexer::TemplateLexer;

    struct UnreadFixture;

    impl UnreadFixture {
        fn may_skip(text: &str) -> bool {
            UnreadTemplate::new(&TemplateLexer::default().lex(text)).may_skip_an_argument()
        }
    }

    #[test]
    fn a_text_without_a_mark_runs_each_argument() {
        for text in [
            "{ let n: usize = 1; v[n] = f(2); }",
            "v[1..][n] = 2 | 1",
            "v[1..][n] = (2) | w[0] | 1",
            "v[1..][n] |= 2 & 1",
            "v[1..][n] = std::vec![2][0]",
            "v[1..][n] = \"a? || if\".len()",
            "v[1..][n] = !(a != b)",
        ] {
            assert!(!UnreadFixture::may_skip(text), "{text}");
        }
    }

    #[test]
    fn a_mark_that_can_skip_repeat_or_leave_is_found() {
        for text in [
            "if a { 1 }",
            "let Some(a) = b else { f() }",
            "match a { }",
            "for a in b { }",
            "while a { }",
            "loop { }",
            "async { a }",
            "fn f() { a }",
            "return a",
            "break",
            "continue",
            "a?",
            "a && b",
            "a || b",
            "|x| x",
            "f(|x| x)",
            "f(move |x| x)",
            "f(|| x)",
            "assert!(a)",
            "my::vec![a]",
            "stringify!(a)",
        ] {
            assert!(UnreadFixture::may_skip(text), "{text}");
        }
    }
}
