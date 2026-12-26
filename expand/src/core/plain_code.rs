use super::lexeme::Lexeme;
use crate::value_name::ValueName;

pub(super) struct PlainCode<'c, 't> {
    lexemes: &'c [Lexeme<'t>],
}

impl<'c, 't> PlainCode<'c, 't> {
    const SYMBOLS: &'static str = "()[],.:&*+-/%<>=!";
    const KEYWORDS: [&'static str; 6] = ["as", "crate", "false", "mut", "super", "true"];
    const SYMBOLS_BEFORE_A_VALUE: &'static str = "([,&*+-/%<>=";
    const SYMBOLS_AFTER_A_VALUE: &'static str = ")],.&*+-/%<>([";

    pub(super) fn new(lexemes: &'c [Lexeme<'t>]) -> Self {
        Self { lexemes }
    }

    pub(super) fn writes_as_a_value(&self, argument: usize) -> bool {
        let mut positions = (0..self.lexemes.len())
            .filter(|position| self.lexemes[*position] == Lexeme::Argument(argument))
            .peekable();
        self.is_an_expression_without_a_binding()
            && positions.peek().is_some()
            && positions.all(|position| self.holds_a_value_at(position))
    }

    fn is_an_expression_without_a_binding(&self) -> bool {
        (0..self.lexemes.len()).all(|position| match self.lexemes[position] {
            Lexeme::Symbol(symbol) => Self::SYMBOLS.contains(symbol),
            Lexeme::Word("as") => Self::may_end_a_cast(&self.lexemes[position + 1..]),
            Lexeme::Word(word) => !ValueName::is_keyword(word) || Self::KEYWORDS.contains(&word),
            _ => true,
        })
    }

    fn may_end_a_cast(after: &[Lexeme]) -> bool {
        matches!(
            after,
            [] | [Lexeme::Word(_) | Lexeme::Symbol(')' | ','), ..]
        )
    }

    fn holds_a_value_at(&self, position: usize) -> bool {
        let before = &self.lexemes[..position];
        let after = &self.lexemes[position + 1..];
        Self::expect_a_value(before)
            && Self::follow_a_value(after)
            && !Self::may_name_an_argument_of_a_macro(before, after)
            && !Self::leave_a_type_list_open(before)
    }

    fn expect_a_value(before: &[Lexeme]) -> bool {
        match before {
            [] | [.., Lexeme::Symbol('.'), Lexeme::Symbol('.')] => true,
            [.., Lexeme::Symbol('&'), Lexeme::Word("mut")] => true,
            [.., Lexeme::Word(_), Lexeme::Symbol('!')] => false,
            [.., Lexeme::Symbol('!')] => true,
            [.., Lexeme::Symbol(symbol)] => Self::SYMBOLS_BEFORE_A_VALUE.contains(*symbol),
            _ => false,
        }
    }

    fn follow_a_value(after: &[Lexeme]) -> bool {
        match after {
            [] | [Lexeme::Word("as") | Lexeme::Symbol('='), ..] => true,
            [Lexeme::Symbol('!'), Lexeme::Symbol('='), ..] => true,
            [Lexeme::Symbol(symbol), ..] => Self::SYMBOLS_AFTER_A_VALUE.contains(*symbol),
            _ => false,
        }
    }

    fn may_name_an_argument_of_a_macro(before: &[Lexeme], after: &[Lexeme]) -> bool {
        before.ends_with(&[Lexeme::Symbol(',')])
            && after.starts_with(&[Lexeme::Symbol('=')])
            && !after.starts_with(&[Lexeme::Symbol('='); 2])
    }

    fn leave_a_type_list_open(before: &[Lexeme]) -> bool {
        let open = (0..before.len()).fold(0_usize, |open, position| match before[position] {
            Lexeme::Symbol('<') if open > 0 || !Self::end_with_a_value(&before[..position]) => {
                open + 1
            }
            Lexeme::Symbol('>') => open.saturating_sub(1),
            _ => open,
        });
        open > 0
    }

    fn end_with_a_value(before: &[Lexeme]) -> bool {
        matches!(
            before,
            [
                ..,
                Lexeme::Argument(_) | Lexeme::Number(_) | Lexeme::Symbol(')' | ']')
            ]
        )
    }
}

#[cfg(test)]
mod tests {
    use crate::core::{ParsedTemplate, TemplateCode};

    struct CodeFixture;

    impl CodeFixture {
        fn surely_writes_its_argument(text: &str) -> bool {
            let template = ParsedTemplate::parse(text).expect("a valid template");
            TemplateCode::of(&template).surely_writes(0)
        }
    }

    #[test]
    fn surely_writes_an_argument_that_stands_as_a_value() {
        for text in [
            "{0}",
            "({0}, 1)",
            "[{0}]",
            "f(2, {0})",
            "f(&mut {0})",
            "{0}(5)",
            "{0}[1].len()",
            "{0} as i64",
            "({0} as {target})",
            "std::convert::identity({0})",
            "vec![{0}]",
            "println!(\"{{}}\", {0})",
            "!{0}",
            "0..{0}",
            "{0} != (1)",
            "f(1, {0} == 2)",
            "*{0} = 5",
            "f(1) < {0}",
            "[1][0] < {0}",
            "1 < {0}",
            "{1} < {0}",
            "parse::<Vec<i64>>({0})",
            "crate::f(true, {0})",
        ] {
            assert!(CodeFixture::surely_writes_its_argument(text), "{text}");
        }
    }

    #[test]
    fn doubts_an_argument_that_rust_can_discard() {
        for text in [
            "7",
            "f(/* {0} */ 5)",
            "f(// {0}\n 5)",
            "\"{0}\".len()",
            "stringify!({0}).len()",
            "stringify![{0}].len()",
            "stringify!{{{0}}}.len()",
            "stringify!{0}.len()",
            "matches!({0}, _)",
            "{{ #[cfg(any())] let _ = {0}; 5 }}",
        ] {
            assert!(!CodeFixture::surely_writes_its_argument(text), "{text}");
        }
    }

    #[test]
    fn doubts_an_argument_beside_a_binding() {
        for text in [
            "{{ let item = 5; {0} }}",
            "match {0} {{ item => item }}",
            "{0}.map(|item| item)",
            "(move || {0})()",
            "f(const {{ 5 }}, {0})",
        ] {
            assert!(!CodeFixture::surely_writes_its_argument(text), "{text}");
        }
    }

    #[test]
    fn doubts_an_argument_that_stands_as_a_part_of_a_name() {
        for text in [
            "(1..5).{0}",
            "item_{0}",
            "{0}_item",
            "'{0}'",
            "{0}::MAX",
            "{0}!(5)",
            "format!(\"{{a}}\", {0} = 5)",
            "f({0}, item.{0})",
        ] {
            assert!(!CodeFixture::surely_writes_its_argument(text), "{text}");
        }
    }

    #[test]
    fn doubts_an_argument_that_stands_as_a_type() {
        for text in [
            "size_of::<{0}>()",
            "size_of::<({0}, Vec<i64>)>()",
            "size_of::<(Vec<i64>, {0})>()",
            "<{0}>::max_value()",
            "5 as {0}",
            "5 as ({0})",
            "0 as *mut {0}",
            "f as fn({0})",
        ] {
            assert!(!CodeFixture::surely_writes_its_argument(text), "{text}");
        }
    }
}
