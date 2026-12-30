use std::ops::Range;

use super::operator::RustText;
use crate::emit::fragment::{Code, Fragment, Precedence};

pub(in crate::emit) struct StatementStart<'t> {
    code: Code,
    continuation: &'t str,
}

impl<'t> StatementStart<'t> {
    const PREFIX_OPERATORS: [char; 4] = ['&', '*', '-', '!'];
    const BLOCK_START: char = '{';
    const INDEX_START: char = '[';
    const STATEMENT_ENDS: [char; 3] = ['{', '}', ';'];
    const ARM_ARROW: &'static str = "=>";

    pub fn new(code: Code) -> Self {
        Self {
            code,
            continuation: "",
        }
    }

    pub fn follows(text: &str) -> bool {
        let before = text.trim_end_matches(|character: char| {
            character.is_whitespace() || Self::PREFIX_OPERATORS.contains(&character)
        });
        before.ends_with(Self::STATEMENT_ENDS) || before.ends_with(Self::ARM_ARROW)
    }

    pub fn continued_by(self, continuation: &'t str) -> Self {
        Self {
            continuation,
            ..self
        }
    }

    pub fn into_code(mut self) -> Code {
        if let Some(block) = self.indexed_block() {
            Self::replace(&mut self.code.fragments, block.end - 1, "})");
            Self::replace(&mut self.code.fragments, block.start, "({");
        }
        self.code
    }

    fn indexed_block(&self) -> Option<Range<usize>> {
        if self.code.precedence == Precedence::Block || !self.starts_with_block() {
            return None;
        }
        let text = self.code.text();
        let operand = Self::without_prefix(&text);
        let length = RustText::new(operand).first_delimited_end()?;
        let start = text.len() - operand.len();
        self.is_index(&operand[length..])
            .then_some(start..start + length)
    }

    fn is_index(&self, after: &str) -> bool {
        let next = after.trim_start().chars().next();
        next.or(self.continuation.chars().next()) == Some(Self::INDEX_START)
    }

    fn starts_with_block(&self) -> bool {
        Self::operand_start(&self.code.fragments) == Some(Self::BLOCK_START)
    }

    fn operand_start(fragments: &[Fragment]) -> Option<char> {
        fragments.iter().find_map(|fragment| match fragment {
            Fragment::Text(text) => Self::without_prefix(text).chars().next(),
            Fragment::Newline => Some('\n'),
            Fragment::Indented(inner) | Fragment::Spanned(_, inner) => Self::operand_start(inner),
        })
    }

    fn without_prefix(text: &str) -> &str {
        text.trim_start_matches(Self::PREFIX_OPERATORS)
    }

    fn replace(fragments: &mut [Fragment], position: usize, brace: &str) {
        let mut start = 0;
        for fragment in fragments {
            let end = start + Code::text_of(std::slice::from_ref(fragment)).len();
            if (start..end).contains(&position) {
                return Self::replace_within(fragment, position - start, brace);
            }
            start = end;
        }
    }

    fn replace_within(fragment: &mut Fragment, position: usize, brace: &str) {
        match fragment {
            Fragment::Text(text) => text.replace_range(position..=position, brace),
            Fragment::Newline => unreachable!("a newline holds no brace"),
            Fragment::Indented(inner) | Fragment::Spanned(_, inner) => {
                Self::replace(inner, position, brace);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::StatementStart;
    use crate::emit::fragment::{Code, Fragment, Precedence};
    use crate::source::{SourceId, Span};

    struct StartFixture;

    impl StartFixture {
        fn written(code: Code) -> String {
            StatementStart::new(code).into_code().text()
        }

        fn unchanged(text: &str) -> bool {
            Self::written(Code::atom(text)) == text
        }

        fn block() -> Vec<Fragment> {
            ["{ owner = ", "v", "; &owner }"]
                .map(|part| Fragment::Text(part.to_string()))
                .to_vec()
        }

        fn indexed(block: Fragment) -> Code {
            Code {
                fragments: vec![block, Fragment::Text("[0].title".to_string())],
                ..Code::atom("")
            }
        }
    }

    #[test]
    fn puts_a_block_that_an_index_follows_in_parentheses() {
        for (text, written) in [
            ("{ &v }[0]", "({ &v })[0]"),
            ("{ &v } [0]", "({ &v }) [0]"),
            ("{ &v }[0].title", "({ &v })[0].title"),
            ("{ &v }[0] + 1", "({ &v })[0] + 1"),
            ("&{ &v }[0].title", "&({ &v })[0].title"),
            ("-{ &v }[0]", "-({ &v })[0]"),
        ] {
            assert_eq!(StartFixture::written(Code::atom(text)), written);
        }
    }

    #[test]
    fn leaves_a_block_that_no_index_follows() {
        assert!(StartFixture::unchanged("{ &v }"));
        assert!(StartFixture::unchanged("{ &v }.len()"));
        assert!(StartFixture::unchanged("&{ &v }.len()"));
        assert!(StartFixture::unchanged("{ &v[0] }.title[0]"));
    }

    #[test]
    fn leaves_a_block_that_does_not_start_the_text() {
        assert!(StartFixture::unchanged("size({ &v }[0])"));
        assert!(StartFixture::unchanged("&size({ &v }[0])"));
        assert!(StartFixture::unchanged("v[0]"));
    }

    #[test]
    fn puts_a_block_that_continues_with_an_index_in_parentheses() {
        for (text, continuation, written) in [
            ("{ &v }", "[0]", "({ &v })"),
            ("{ &v }", ".len()", "{ &v }"),
            ("{ &v }.first()", "[0]", "{ &v }.first()"),
        ] {
            let start = StatementStart::new(Code::atom(text)).continued_by(continuation);
            assert_eq!(start.into_code().text(), written);
        }
    }

    #[test]
    fn follows_the_text_that_ends_a_statement_or_opens_an_arm_or_a_block() {
        for text in ["{", "{ f(); ", "{ if c {}", "match n { _ => ", "{ f(); &*"] {
            assert!(StatementStart::follows(text), "{text}");
        }
        for text in ["", "&", "f(", "let x = ", "{ a + "] {
            assert!(!StatementStart::follows(text), "{text}");
        }
    }

    #[test]
    fn leaves_code_that_is_a_whole_block() {
        let code = Code::with("{ &v }[0]", Precedence::Block);
        assert_eq!(StartFixture::written(code), "{ &v }[0]");
    }

    #[test]
    fn leaves_code_without_text() {
        assert_eq!(StartFixture::written(Code::block(Vec::new())), "");
    }

    #[test]
    fn leaves_a_block_on_a_later_line() {
        let code = Code {
            fragments: vec![Fragment::Newline, Fragment::Text("{ &v }[0]".to_string())],
            ..Code::atom("")
        };
        assert_eq!(StartFixture::written(code), "\n{ &v }[0]");
    }

    #[test]
    fn writes_the_parentheses_inside_the_fragment_that_holds_the_block() {
        for block in [
            Fragment::Spanned(Span::new(SourceId::new(0), 0..1), StartFixture::block()),
            Fragment::Indented(StartFixture::block()),
        ] {
            assert_eq!(
                StartFixture::written(StartFixture::indexed(block)),
                "({ owner = v; &owner })[0].title"
            );
        }
    }
}
