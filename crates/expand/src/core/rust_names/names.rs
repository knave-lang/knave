use super::macro_calls::MacroCalls;
use super::name_reader::{NameReader, ReadName};
use super::rust_name::RustName;
use super::rust_token::RustToken;
use crate::core::lexeme::Lexeme;
use crate::core::template_lexer::TemplateLexer;
use crate::core::template_paths::TemplatePaths;
use crate::core::template_tokens::Unsupported;

pub struct RustNames<'t> {
    lexemes: Vec<Lexeme<'t>>,
    names: Vec<ReadName<'t>>,
}

impl<'t> RustNames<'t> {
    pub fn of(text: &'t str) -> Result<Self, Unsupported> {
        let mut lexer = TemplateLexer::default();
        let lexemes = lexer.lex(text);
        if !lexer.in_code() {
            return Err(Unsupported);
        }
        let names = NameReader::new(&RustToken::all_of(&lexemes)).read()?;
        Ok(Self { lexemes, names })
    }

    pub fn all(&self) -> impl Iterator<Item = RustName<'t>> {
        self.names.iter().map(|read| read.name)
    }

    pub fn in_paths(&self) -> impl Iterator<Item = RustName<'t>> {
        (self.names.iter())
            .filter(|read| read.is_in_a_path)
            .map(|read| read.name)
    }

    pub fn of_called_macros(&self) -> impl Iterator<Item = &'t str> {
        MacroCalls::named_in(&self.lexemes).filter(|name| !TemplatePaths::is_keyword(name))
    }

    pub fn include_the_word(&self, word: &str) -> bool {
        self.lexemes.contains(&Lexeme::Word(word))
    }
}

#[cfg(test)]
mod tests {
    use super::RustNames;

    struct NamesFixture;

    impl NamesFixture {
        fn paths(text: &str) -> Vec<&str> {
            let names = RustNames::of(text).expect("the text is Rust code");
            names.in_paths().map(|name| name.first()).collect()
        }

        fn types(text: &str) -> Vec<&str> {
            let names = RustNames::of(text).expect("the text is a Rust type");
            names.all().map(|name| name.first()).collect()
        }

        fn macros(text: &str) -> Vec<&str> {
            let names = RustNames::of(text).expect("the text is Rust code");
            names.of_called_macros().collect()
        }
    }

    #[test]
    fn a_path_is_named_by_its_first_segment() {
        for (text, roots) in [
            ("a::b::c(d)", vec!["a"]),
            ("a :: b", vec!["a"]),
            ("return a::b", vec!["a"]),
            ("x.b::<c::D>()", vec!["c"]),
            ("x.b()", vec![]),
            ("0..a::B", vec!["a"]),
            ("x..a::B", vec!["a"]),
            ("r#a::b", vec!["a"]),
            ("x as a::B", vec!["a"]),
            ("a::<b>()", vec![]),
            ("a::b::<c>()", vec!["a"]),
        ] {
            assert_eq!(NamesFixture::paths(text), roots, "{text}");
        }
    }

    #[test]
    fn a_text_is_refused_when_a_separator_follows_no_segment_of_a_path() {
        for text in [
            "::a::b",
            "return ::a::b",
            "{ let x: ::a::B = c; }",
            "|x| -> ::a::b { x }",
            "x > ::a::b",
            "[b; (c < d && 4 > ::a::E) as usize]",
            "a::<b>::c()",
            "<a as b>::c()",
            "dyn for<'x> ::a::B<'x>",
            "&'x ::a::B",
            "&'r#x ::a::B",
            "break 'x ::a::b()",
            "{ use ::a::b; c }",
            "{ use ::{a::b, c}; d }",
            "{ use ::{a::{b, c}, d}; e }",
            "{ use {::{a::b}, c}; d }",
        ] {
            assert!(RustNames::of(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_text_is_refused_when_an_apostrophe_starts_no_literal_and_no_word() {
        for text in ["['\\x00", "f!('r\"\")", "a '", "' + a"] {
            assert!(RustNames::of(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_text_is_refused_when_a_literal_may_start_in_a_suffix_or_a_raw_name() {
        for text in [
            "f!(\"a\"r\"\\\" x\" y \"\\\" z\")",
            "f!('a'r\"\\\" x\" y \"\\\" z\")",
            "f!(r#r\"\\\" x\" y \"\\\" z\")",
            "f!(\"a\"'b')",
        ] {
            assert!(RustNames::of(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_literal_that_a_symbol_or_a_word_comes_before_is_clear() {
        for text in ["a(\"b\", 'c')", "return \"a\"", "'a'..='b'", "\"a\""] {
            assert!(RustNames::of(text).is_ok(), "{text}");
        }
    }

    #[test]
    fn an_import_names_each_root_of_its_tree() {
        for (text, roots) in [
            ("{ use a::b; c }", vec!["a"]),
            ("{ use a; b }", vec!["a"]),
            ("{ use a as b; c }", vec!["a"]),
            ("{ use a::*; b }", vec!["a"]),
            ("{ use a::{b::c, d::{e, f}, g as h}; i }", vec!["a"]),
            ("{ use {a::b, c}; d }", vec!["a", "c"]),
            ("{ use {a::{b, c}, d}; e }", vec!["a", "d"]),
            ("{ use a::{b, c}; d::e }", vec!["a", "d"]),
            ("{ extern crate a as b; c }", vec!["a"]),
            ("{ pub(crate) struct A; b }", vec![]),
        ] {
            assert_eq!(NamesFixture::paths(text), roots, "{text}");
        }
    }

    #[test]
    fn a_string_and_a_comment_name_nothing() {
        for text in [
            "x.expect(\"use a::b and impl c!()\")",
            "x /* use a::b */",
            "r#\"a::b\"#",
            "{ // a::b!()\n x }",
        ] {
            let names = RustNames::of(text).expect("the text is Rust code");
            assert_eq!(names.in_paths().count(), 0, "{text}");
            assert_eq!(names.of_called_macros().count(), 0, "{text}");
            assert!(!names.include_the_word("impl"), "{text}");
        }
    }

    #[test]
    fn the_input_of_a_macro_is_code() {
        assert_eq!(NamesFixture::paths("b!(\"{}\", a::c())"), ["a"]);
        assert_eq!(NamesFixture::macros("b!(c![1])"), ["b", "c"]);
    }

    #[test]
    fn a_macro_is_called_with_or_without_a_space() {
        for text in ["a!(x)", "a! (x)", "b::a ! [x]", "a!{x}"] {
            assert_eq!(NamesFixture::macros(text), ["a"], "{text}");
        }
        for text in ["!(x)", "return !(x)", "a != (x)", "a && !(x)", "a + (x)"] {
            assert!(NamesFixture::macros(text).is_empty(), "{text}");
        }
    }

    #[test]
    fn a_type_names_each_word_but_a_lifetime_a_keyword_and_a_bound_type() {
        for (text, names) in [
            ("a<b, [c; 4]>", vec!["a", "b", "c"]),
            ("&'x mut dyn a<B = c>", vec!["a", "c"]),
            ("extern \"C\" fn(a) -> b", vec!["a", "b"]),
            ("&'r#x a", vec!["a"]),
            ("a: b::C", vec!["a", "b"]),
        ] {
            assert_eq!(NamesFixture::types(text), names, "{text}");
        }
    }

    #[test]
    fn a_name_holds_its_second_segment() {
        for (text, second) in [("a::b::c", Some("b")), ("a::<c>", None), ("a::*", None)] {
            let names = RustNames::of(text).expect("the text is Rust code");
            let first = names.all().next().expect("the text holds a name");
            assert_eq!(first.second(), second, "{text}");
        }
    }

    #[test]
    fn a_text_that_ends_in_a_string_or_a_comment_is_refused() {
        for text in ["\"a", "a /* b", "r#\"a\""] {
            assert!(RustNames::of(text).is_err(), "{text}");
        }
    }
}
