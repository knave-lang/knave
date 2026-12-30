use crate::emit::fragment::{Code, Fragment, Grouping};

pub(in crate::emit) struct StatementStart {
    code: Code,
    continuation: Option<char>,
}

impl StatementStart {
    const PREFIX_OPERATORS: &'static [u8] = b"&*-!";
    const INDEX_START: char = '[';
    const STATEMENT_ENDS: &'static [u8] = b"{};";
    const ARM_ARROW: &'static [u8] = b"=>";

    pub fn new(code: Code) -> Self {
        Self {
            code,
            continuation: None,
        }
    }

    pub fn follows(text: &str) -> bool {
        let bytes = text.as_bytes();
        let Some(last) = bytes.iter().rposition(|byte| !Self::is_prefix(*byte)) else {
            return false;
        };
        Self::STATEMENT_ENDS.contains(&bytes[last]) || bytes[..=last].ends_with(Self::ARM_ARROW)
    }

    pub fn continued_by(self, continuation: &str) -> Self {
        Self {
            continuation: continuation.trim_start().chars().next(),
            ..self
        }
    }

    pub fn into_code(mut self) -> Code {
        if Self::starts_with_owner(&self.code.fragments) {
            Self::enclose_indexed_owner(&mut self.code.fragments, self.continuation);
        }
        self.code
    }

    fn starts_with_owner(fragments: &[Fragment]) -> bool {
        match fragments.iter().find(|part| Self::starts_operand(part)) {
            Some(Fragment::Grouped(Grouping::OwnerBlock, _)) => true,
            Some(Fragment::Grouped(_, inner) | Fragment::Spanned(_, inner)) => {
                Self::starts_with_owner(inner)
            }
            _ => false,
        }
    }

    fn enclose_indexed_owner(fragments: &mut Vec<Fragment>, continuation: Option<char>) {
        let Some(start) = fragments.iter().position(Self::starts_operand) else {
            return;
        };
        let after = Self::first_character(&fragments[start + 1..]).or(continuation);
        match &mut fragments[start] {
            Fragment::Grouped(Grouping::OwnerBlock, _) if after == Some(Self::INDEX_START) => {
                fragments.insert(start + 1, Fragment::Text(")".to_string()));
                fragments.insert(start, Fragment::Text("(".to_string()));
            }
            Fragment::Grouped(Grouping::Indented, inner) | Fragment::Spanned(_, inner) => {
                Self::enclose_indexed_owner(inner, after);
            }
            _ => {}
        }
    }

    fn starts_operand(fragment: &Fragment) -> bool {
        !matches!(fragment, Fragment::Text(text) if text.bytes().all(Self::is_prefix))
    }

    fn is_prefix(byte: u8) -> bool {
        byte.is_ascii_whitespace() || Self::PREFIX_OPERATORS.contains(&byte)
    }

    fn first_character(fragments: &[Fragment]) -> Option<char> {
        fragments.iter().find_map(|fragment| match fragment {
            Fragment::Text(text) => text.trim_start().chars().next(),
            Fragment::Newline => None,
            Fragment::Grouped(_, inner) | Fragment::Spanned(_, inner) => {
                Self::first_character(inner)
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::StatementStart;
    use crate::core::TextOrigin;
    use crate::emit::fragment::{Code, Fragment, Precedence};
    use crate::emit::template::OwnerBlock;
    use crate::source::{SourceId, Span};

    struct StartFixture;

    impl StartFixture {
        fn written(before: &str, after: &str) -> String {
            let code = Self::around(Self::owner_block(), before, after);
            StatementStart::new(code).into_code().text()
        }

        fn unchanged(code: Code) -> bool {
            let text = code.text();
            StatementStart::new(code).into_code().text() == text
        }

        fn owner_block() -> Code {
            OwnerBlock::marked(Code::atom("{ &v }"), TextOrigin::OwnerBlock)
        }

        fn around(block: Code, before: &str, after: &str) -> Code {
            let parts = vec![Code::atom(before), block, Code::atom(after)];
            Code::joined(parts, Precedence::Atom)
        }
    }

    #[test]
    fn puts_an_owner_block_that_an_index_follows_in_parentheses() {
        for (before, after, written) in [
            ("", "[0]", "({ &v })[0]"),
            ("", " [0]", "({ &v }) [0]"),
            ("", "[0].title", "({ &v })[0].title"),
            ("", "[0] + 1", "({ &v })[0] + 1"),
            ("&", "[0].title", "&({ &v })[0].title"),
            ("-", "[0]", "-({ &v })[0]"),
            ("!*", "[0]", "!*({ &v })[0]"),
        ] {
            assert_eq!(StartFixture::written(before, after), written);
        }
    }

    #[test]
    fn leaves_an_owner_block_that_no_index_follows() {
        for (before, after) in [("", ""), ("", ".len()"), ("&", ".title[0]")] {
            let code = StartFixture::around(StartFixture::owner_block(), before, after);
            assert!(StartFixture::unchanged(code));
        }
    }

    #[test]
    fn leaves_an_owner_block_that_does_not_start_the_text() {
        for before in ["size(", "&size(", "n + "] {
            let code = StartFixture::around(StartFixture::owner_block(), before, "[0])");
            assert!(StartFixture::unchanged(code));
        }
    }

    #[test]
    fn leaves_a_block_that_a_template_of_the_program_writes() {
        for text in [
            "{ println!(\"start\"); } [4, 5].iter().for_each(show)",
            "{ println!(\"start\") } [4, 5].iter().for_each(show)",
            "{ println!(\"{}\", 4); } [4]",
            "{ let _ = 4; } [4, 5].iter().for_each(show)",
            "{ println!(\"x\"); } [1, 2].len() as i64",
            "&{ &v }[0]",
        ] {
            for origin in [TextOrigin::Written, TextOrigin::Embedded] {
                assert!(StartFixture::unchanged(OwnerBlock::marked(
                    Code::atom(text),
                    origin
                )));
            }
        }
    }

    #[test]
    fn leaves_an_owner_block_inside_a_block_of_the_program() {
        let code = StartFixture::around(OwnerBlock::indexed(), "{ show(", "); } [4]");
        assert!(StartFixture::unchanged(code));
    }

    #[test]
    fn puts_an_owner_block_that_continues_with_an_index_in_parentheses() {
        for (after, continuation, written) in [
            ("", "[0]", "({ &v })"),
            ("", " [0]", "({ &v })"),
            ("", ".len()", "{ &v }"),
            (".first()", "[0]", "{ &v }.first()"),
        ] {
            let code = StartFixture::around(StartFixture::owner_block(), "", after);
            let start = StatementStart::new(code).continued_by(continuation);
            assert_eq!(start.into_code().text(), written);
        }
    }

    #[test]
    fn adds_the_parentheses_once() {
        let once = StatementStart::new(OwnerBlock::indexed()).into_code();
        assert_eq!(once.text(), "({ &v })[0]");
        assert!(StartFixture::unchanged(once));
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
    fn leaves_code_without_text() {
        assert!(StartFixture::unchanged(Code::block(Vec::new())));
    }

    #[test]
    fn leaves_an_owner_block_on_a_later_line() {
        let mut code = OwnerBlock::indexed();
        code.fragments.insert(0, Fragment::Newline);
        assert!(StartFixture::unchanged(code));
    }

    #[test]
    fn finds_an_index_on_a_later_line() {
        let code = StartFixture::around(StartFixture::owner_block(), "", "[0]");
        let mut fragments = code.fragments;
        fragments.insert(fragments.len() - 1, Fragment::Newline);
        let written = StatementStart::new(Code::block(fragments)).into_code();
        assert_eq!(written.text(), "({ &v })\n[0]");
    }

    #[test]
    fn finds_the_owner_block_and_the_index_inside_other_fragments() {
        let span = Span::new(SourceId::new(0), 0..1);
        for wrap in [
            |code: Code, span| code.spanned(span),
            |code: Code, _| Code::block(vec![Fragment::indented(code.fragments)]),
        ] {
            let block = wrap(StartFixture::owner_block(), span);
            let index = wrap(Code::atom("[0]"), span);
            let code = Code::joined(vec![block, index], Precedence::Atom);
            assert_eq!(StatementStart::new(code).into_code().text(), "({ &v })[0]");
        }
    }
}
