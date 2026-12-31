use crate::core::{ParsedTemplate, Piece, TemplateCode};
use crate::emit::template::Identifier;

pub struct WholeText;

impl WholeText {
    const MARKS_THAT_JOIN_A_WORD: [&'static str; 2] = [Identifier::RAW_MARK, "\\"];
    const ESCAPES_WITHIN_A_WORD: [&'static str; 3] = ["\\u", "\\x", "\\\n"];

    pub fn is_read_in(rust: &str) -> bool {
        Self::spells_each_word(rust) && Self::shows_each_name(rust)
    }

    fn spells_each_word(rust: &str) -> bool {
        rust.is_ascii() && !(Self::ESCAPES_WITHIN_A_WORD.iter()).any(|escape| rust.contains(escape))
    }

    fn shows_each_name(rust: &str) -> bool {
        ParsedTemplate::parse(rust).is_ok_and(|text| {
            Self::lets_no_binding_out(&text)
                && !TemplateCode::of(&text).may_call_an_unknown_macro()
                && !Self::joins_a_placeholder(text.pieces())
        })
    }

    fn lets_no_binding_out(text: &ParsedTemplate) -> bool {
        text.operation().expression().is_ok() || TemplateCode::of(text).is_one_block()
    }

    fn joins_a_placeholder(pieces: &[Piece]) -> bool {
        (pieces.windows(2)).any(|pair| match (&pair[0], &pair[1]) {
            (Piece::Literal(before), _) => Self::ends_within_a_word(before),
            (_, Piece::Literal(after)) => Identifier::leading_length(after.as_bytes()) > 0,
            _ => true,
        })
    }

    fn ends_within_a_word(literal: &str) -> bool {
        !Identifier::ending(literal).text().is_empty()
            || (Self::MARKS_THAT_JOIN_A_WORD.iter()).any(|mark| literal.ends_with(mark))
    }
}

#[cfg(test)]
mod tests {
    use super::WholeText;

    struct WholeFixture;

    impl WholeFixture {
        fn assert_read(texts: &[&str]) {
            for text in texts {
                assert!(WholeText::is_read_in(text), "{text}");
            }
        }

        fn assert_unread(texts: &[&str]) {
            for text in texts {
                assert!(!WholeText::is_read_in(text), "{text}");
            }
        }
    }

    #[test]
    fn one_expression_is_read_whole() {
        WholeFixture::assert_read(&[
            "**seen",
            "std::convert::identity({0})",
            "(*{0}).lock().unwrap()",
            "{0} // the lock",
            r##"{0}.join(r#"; let extra = 5"#)"##,
            "Vec::<{t}>::with_capacity({0})",
        ]);
    }

    #[test]
    fn a_text_that_can_hide_the_spelling_of_a_word_is_not_read_whole() {
        WholeFixture::assert_unread(&[
            r#"format!("{{\u{{73}}een}}")"#,
            r#"format!("{{\x73een}}")"#,
            "format!(\"{{se\\\n   en}}\")",
            "**e\u{301}",
            "**\u{e9}",
        ]);
        WholeFixture::assert_read(&[r#"println!("a\n\t")"#]);
    }

    #[test]
    fn one_block_is_read_whole() {
        WholeFixture::assert_read(&[
            "{{ let cell: &'static i64 = Box::leak(Box::new(7)); cell }}",
            "{{ use std::io::Write as _; let mut out = std::io::stdout(); out.flush().unwrap(); {0} }}",
            "{{ fn five() -> i64 {{ 5 }} five() }}",
            "{{ const FIVE: i64 = 5; FIVE }}",
        ]);
    }

    #[test]
    fn a_text_that_can_leave_a_binding_behind_is_not_read_whole() {
        WholeFixture::assert_unread(&[
            "{0}; let extra = 5",
            "let extra = 5",
            "{0}; use std::cmp::max as biggest",
            "{0}; fn five() -> i64 {{ 5 }}",
            "{0}; const FIVE: i64 = 5",
            "{0}; macro_rules! five {{ () => {{ 5 }} }}",
            "{{ {0} }}; let extra = 5",
            "{{ let first: i64 = 1; first }} {{ let second: i64 = 2; second }}",
            "{0} /* the lock */; let extra = 5",
            "{{ let first: i64 = 1;",
            "[{{ let first: i64 = 1; first }}]",
        ]);
    }

    #[test]
    fn a_macro_that_evaluates_each_argument_is_read_whole() {
        WholeFixture::assert_read(&[
            "format!(\"{{}}\", {0})",
            "std::format!(\"{{}}\", {0})",
            "std::vec![{0}]",
            "{{ ::std::vec![{0}] }}",
            "{{ let items: Vec<i64> = ::std::vec![{0}]; items }}",
            "{{ let items: Vec<i64> = vec![{0}]; items }}",
            "{0} != 5",
        ]);
    }

    #[test]
    fn a_text_that_can_call_an_unknown_macro_is_not_read_whole() {
        WholeFixture::assert_unread(&[
            "include!(\"part.txt\")",
            "vec![include!(\"part.txt\")]",
            "{{ let part: i64 = include!(\"part.txt\"); part }}",
            "glue::vec![{0}]",
            "glue::std::vec![{0}]",
            "::glue::std::vec![{0}]",
            "crate::glue::std::vec![{0}]",
            "{{ macro_rules! vec {{ () => {{ 5 }} }} 1 }}",
            "{{ use glue::vec; {0} }}",
            "{{ use std::include as vec; {0} }}",
            "{{ use std::io::Write; use glue::vec; {0} }}",
            "{{ extern crate glue as std; {0} }}",
            "{{ #[glue] fn five() {{}} {0} }}",
        ]);
    }

    #[test]
    fn a_text_that_joins_a_placeholder_to_a_word_is_not_read_whole() {
        WholeFixture::assert_unread(&[
            "**{0}een",
            "**se{0}",
            "**{0}2",
            "**{0}_2",
            "**se_{0}",
            "**r#{0}",
            "**{0}{1}",
            "format!(\"{{\\{0}}}\")",
            "format!(\"{{s{0}}}\")",
        ]);
    }

    #[test]
    fn a_block_that_joins_a_placeholder_to_a_word_is_not_read_whole() {
        WholeFixture::assert_unread(&[
            "{{ **{0}een }}",
            "{{ **se{0} }}",
            "{{ **r#{0} }}",
            "{{ **{0}{1} }}",
        ]);
        WholeFixture::assert_read(&["{{ **{0} }}", "{{ {0} + {1} }}"]);
    }
}
