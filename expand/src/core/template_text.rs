use super::lexeme::Lexeme;

pub(super) struct TemplateText<'t> {
    lexemes: Vec<Lexeme<'t>>,
    quotes_an_argument: bool,
}

impl<'t> TemplateText<'t> {
    const OPERATORS: &'static str = "+-*/%!<>=&|^";
    const CAST: &'static str = "as";
    const CALL: char = '(';
    const MEMBER: char = '.';
    const MACRO: char = '!';
    const ASSIGNMENT: char = '=';
    const ARM_ARROW: (char, char) = ('=', '>');
    const COMPARISON_STARTS: &'static str = "!<>";
    const PURE_SYMBOLS: &'static str = "+-*/%<>^.:()[],";
    const IMPURE_WORDS: [&'static str; 17] = [
        "async", "break", "continue", "else", "for", "if", "let", "loop", "match", "move", "mut",
        "ref", "return", "static", "unsafe", "while", "yield",
    ];
    const GENERICS_START: char = '<';
    const GENERICS_END: char = '>';
    const PATH_SEPARATOR: char = ':';
    const OPENING_BRACKETS: &'static str = "([{";
    const CLOSING_BRACKETS: &'static str = ")]}";
    const PROMOTABLE_FUNCTIONS: [&'static str; 6] = [
        "align_of",
        "max_value",
        "min_value",
        "null",
        "null_mut",
        "size_of",
    ];
    const LITERAL_MACROS: [&'static str; 9] = [
        "cfg",
        "column",
        "concat",
        "env",
        "file",
        "line",
        "module_path",
        "option_env",
        "stringify",
    ];

    pub(super) fn new(lexemes: Vec<Lexeme<'t>>, quotes_an_argument: bool) -> Self {
        Self {
            lexemes: Self::without_literal_macro_arguments(lexemes),
            quotes_an_argument,
        }
    }

    pub(super) fn calls(&self) -> bool {
        self.calls_function() || self.calls_macro()
    }

    pub(super) fn is_operand(&self, argument: usize) -> bool {
        (1..self.lexemes.len()).any(|second| {
            !self.is_arm_arrow_beside(second)
                && match self.lexemes[second - 1..=second] {
                    [Lexeme::Argument(index), Lexeme::Symbol(symbol)]
                    | [Lexeme::Symbol(symbol), Lexeme::Argument(index)] => {
                        index == argument && Self::OPERATORS.contains(symbol)
                    }
                    _ => false,
                }
        })
    }

    pub(super) fn is_pure(&self) -> bool {
        !self.quotes_an_argument
            && (0..self.lexemes.len()).all(|position| self.is_pure_at(position))
    }

    fn is_arm_arrow_beside(&self, position: usize) -> bool {
        let symbol_at =
            |at: usize| self.lexemes.get(at) == Some(&Lexeme::Symbol(Self::ARM_ARROW.0));
        let arrow_ends_at = |at: usize| {
            self.lexemes.get(at) == Some(&Lexeme::Symbol(Self::ARM_ARROW.1))
                && at.checked_sub(1).is_some_and(symbol_at)
        };
        arrow_ends_at(position - 1) || arrow_ends_at(position + 1)
    }

    fn is_pure_at(&self, position: usize) -> bool {
        match self.lexemes[position] {
            Lexeme::Word(word) => !Self::IMPURE_WORDS.contains(&word),
            Lexeme::Symbol(symbol) => self.is_pure_symbol(position, symbol),
            Lexeme::Argument(_) => !self.calls_through_argument_at(position),
            Lexeme::Number(_) | Lexeme::Text | Lexeme::Character => true,
        }
    }

    fn is_pure_symbol(&self, position: usize, symbol: char) -> bool {
        match symbol {
            Self::MACRO => !self.calls_macro_at(position),
            Self::ASSIGNMENT => self.compares_at(position),
            Self::MEMBER => !self.calls_method_at(position),
            other => Self::PURE_SYMBOLS.contains(other),
        }
    }

    fn calls_through_argument_at(&self, argument: usize) -> bool {
        match self.lexemes.get(argument + 1..).unwrap_or_default() {
            [Lexeme::Symbol(Self::CALL), ..] => true,
            [
                Lexeme::Symbol(Self::MACRO),
                Lexeme::Symbol(Self::ASSIGNMENT),
                ..,
            ] => false,
            [Lexeme::Symbol(Self::MACRO), ..] => true,
            _ => false,
        }
    }

    fn calls_method_at(&self, member: usize) -> bool {
        matches!(
            self.lexemes.get(member + 1..).unwrap_or_default(),
            [Lexeme::Argument(_), ..]
                | [
                    Lexeme::Word(_),
                    Lexeme::Symbol(Self::CALL | Self::PATH_SEPARATOR),
                    ..
                ]
        )
    }

    fn calls_macro_at(&self, position: usize) -> bool {
        let after_a_word = position
            .checked_sub(1)
            .is_some_and(|before| matches!(self.lexemes[before], Lexeme::Word(_)));
        after_a_word && self.lexemes.get(position + 1) != Some(&Lexeme::Symbol(Self::ASSIGNMENT))
    }

    fn compares_at(&self, position: usize) -> bool {
        let symbol_at = |offset: Option<usize>| match offset.and_then(|at| self.lexemes.get(at)) {
            Some(Lexeme::Symbol(symbol)) => Some(*symbol),
            _ => None,
        };
        let before = symbol_at(position.checked_sub(1));
        let earlier = symbol_at(position.checked_sub(2));
        match (before, symbol_at(Some(position + 1))) {
            (_, Some(Self::ASSIGNMENT)) | (Some(Self::ASSIGNMENT), _) => true,
            (Some(start), _) => Self::COMPARISON_STARTS.contains(start) && earlier != Some(start),
            (None, _) => false,
        }
    }

    fn without_literal_macro_arguments(mut lexemes: Vec<Lexeme<'t>>) -> Vec<Lexeme<'t>> {
        let mut position = 0;
        while position < lexemes.len() {
            if Self::opens_literal_macro(&lexemes[position..]) {
                let open = position + 2;
                let close = Self::matching_close(&lexemes, open);
                lexemes.drain(open + 1..close);
            }
            position += 1;
        }
        lexemes
    }

    fn opens_literal_macro(lexemes: &[Lexeme]) -> bool {
        matches!(
            lexemes,
            [Lexeme::Word(name), Lexeme::Symbol(Self::MACRO), Lexeme::Symbol(open), ..]
                if Self::LITERAL_MACROS.contains(name) && Self::OPENING_BRACKETS.contains(*open)
        )
    }

    fn matching_close(lexemes: &[Lexeme], open: usize) -> usize {
        let mut depth = 0;
        (open..lexemes.len())
            .find(|&position| {
                depth += Self::bracket_depth(&lexemes[position]);
                depth == 0
            })
            .unwrap_or(lexemes.len())
    }

    fn bracket_depth(lexeme: &Lexeme) -> i32 {
        match lexeme {
            Lexeme::Symbol(symbol) if Self::OPENING_BRACKETS.contains(*symbol) => 1,
            Lexeme::Symbol(symbol) if Self::CLOSING_BRACKETS.contains(*symbol) => -1,
            _ => 0,
        }
    }

    fn calls_function(&self) -> bool {
        self.positions_of(Self::CALL)
            .filter_map(|open| self.callee(open))
            .any(Self::names_function)
    }

    fn calls_macro(&self) -> bool {
        self.positions_of(Self::MACRO).any(|position| {
            self.calls_macro_at(position)
                && !matches!(self.lexemes[position - 1],
                    Lexeme::Word(name) if Self::LITERAL_MACROS.contains(&name))
        })
    }

    fn positions_of(&self, symbol: char) -> impl Iterator<Item = usize> + '_ {
        (0..self.lexemes.len())
            .filter(move |&position| self.lexemes[position] == Lexeme::Symbol(symbol))
    }

    fn callee(&self, open: usize) -> Option<&'t str> {
        let before = open.checked_sub(1)?;
        match self.lexemes[before] {
            Lexeme::Word(name) if name != Self::CAST => Some(name),
            Lexeme::Symbol(Self::GENERICS_END) => self.turbofish_callee(before),
            _ => None,
        }
    }

    fn turbofish_callee(&self, end: usize) -> Option<&'t str> {
        let start = self.generics_start(end)?;
        match self.lexemes.get(start.checked_sub(3)?..start)? {
            [
                Lexeme::Word(name),
                Lexeme::Symbol(Self::PATH_SEPARATOR),
                Lexeme::Symbol(Self::PATH_SEPARATOR),
            ] => Some(name),
            _ => None,
        }
    }

    fn generics_start(&self, end: usize) -> Option<usize> {
        let mut depth = 0;
        (0..=end).rev().find(|&position| {
            depth += self.nesting(position);
            depth == 0
        })
    }

    fn nesting(&self, position: usize) -> i32 {
        match self.lexemes[position] {
            Lexeme::Symbol(Self::GENERICS_END) => 1,
            Lexeme::Symbol(Self::GENERICS_START) => -1,
            _ => 0,
        }
    }

    fn names_function(name: &str) -> bool {
        !name.starts_with(char::is_uppercase) && !Self::PROMOTABLE_FUNCTIONS.contains(&name)
    }
}

#[cfg(test)]
mod tests {
    use crate::core::ParsedTemplate;

    struct TextFixture;

    impl TextFixture {
        fn calls(text: &str) -> bool {
            Self::parsed(text).operation().text().calls()
        }

        fn is_operand(text: &str, argument: usize) -> bool {
            Self::parsed(text).operation().text().is_operand(argument)
        }

        fn is_pure(text: &str) -> bool {
            Self::parsed(text).operation().text().is_pure()
        }

        fn parsed(text: &str) -> ParsedTemplate {
            ParsedTemplate::parse(text).expect("a valid template")
        }
    }

    #[test]
    fn finds_no_call_in_an_operator_or_a_promoted_value() {
        for text in [
            "{0} + {1}",
            "{0} as i64",
            "{0}..10",
            "&{0}[{1}]",
            "{0}.line != 1",
            "Some({0})",
            "std::mem::size_of::<i64>() + {0}",
            "stringify!(f({0}))",
            "cfg!(any(unix, windows)) == {0}",
            "(stringify!(vec![{0}]), 1)",
        ] {
            assert!(!TextFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn finds_a_function_method_or_macro_call() {
        for text in [
            "{0}.len()",
            "Box::new({0})",
            "{0}.parse::<{target}>()",
            "{0}.collect::<Vec<_>>()",
            "{{ let x = {0}; f(x) }}",
            "vec![{0}]",
            "dbg!({0}) + 1",
        ] {
            assert!(TextFixture::calls(text), "{text}");
        }
    }

    #[test]
    fn names_the_arguments_beside_an_operator() {
        assert!(TextFixture::is_operand("{0} == {1}", 1));
        assert!(TextFixture::is_operand("-{0}", 0));
        assert!(TextFixture::is_operand(
            "if {0} == {1} {{ true }} else {{ false }}",
            0
        ));
        assert!(!TextFixture::is_operand("({0}, -1)", 0));
        assert!(!TextFixture::is_operand("{0} as i64", 0));
        assert!(!TextFixture::is_operand("\"{0}\" == \"a\"", 0));
    }

    #[test]
    fn reads_no_operand_beside_a_match_arm_arrow() {
        for text in [
            "{{ match 0 {{ _ => {0}.is_empty() }} }}",
            "match {1} {{ {0} => 1, _ => 2 }}",
        ] {
            assert!(!TextFixture::is_operand(text, 0), "{text}");
        }
    }

    #[test]
    fn finds_a_plain_expression_pure() {
        for text in [
            "{0} % 2 == 0",
            "{0} <= 1",
            "u8::is_multiple_of({0}, 2)",
            "[{0}, 1][0]",
            "{0} + 1 != i64::MAX",
            "{0} + 1 // a = b",
        ] {
            assert!(TextFixture::is_pure(text), "{text}");
        }
    }

    #[test]
    fn finds_any_text_that_could_write_impure() {
        for text in [
            "{0} = 7",
            "x <<= {0}",
            "&{0}",
            "{{ let r = &mut {0}; *r += 1; *r }}",
            "println!(\"{{}}\", {0})",
            "[{0}.{1}()][0]",
            "{1}({0})",
            "{1}!({0})",
            "\"{1}\" != \"\"",
            "{0}.max(1) as u32",
            "if {0} {{ 1 }} else {{ 2 }}",
        ] {
            assert!(!TextFixture::is_pure(text), "{text}");
        }
    }
}
