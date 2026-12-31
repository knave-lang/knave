use super::macro_calls::MacroCalls;
use super::name_groups::NameGroup;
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
    pub fn in_code(text: &'t str) -> Result<Self, Unsupported> {
        Self::within(NameGroup::Code, text)
    }

    pub fn in_type(text: &'t str) -> Result<Self, Unsupported> {
        Self::within(NameGroup::Types, text)
    }

    fn within(outermost: NameGroup, text: &'t str) -> Result<Self, Unsupported> {
        let mut lexer = TemplateLexer::default();
        let lexemes = lexer.lex(text);
        if !lexer.in_code() {
            return Err(Unsupported);
        }
        let names = NameReader::new(&RustToken::all_of(&lexemes), outermost).read();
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
            let names = RustNames::in_code(text).expect("the text is Rust code");
            names.in_paths().map(|name| name.first()).collect()
        }

        fn types(text: &str) -> Vec<&str> {
            let names = RustNames::in_type(text).expect("the text is a Rust type");
            names.all().map(|name| name.first()).collect()
        }

        fn macros(text: &str) -> Vec<&str> {
            let names = RustNames::in_code(text).expect("the text is Rust code");
            names.of_called_macros().collect()
        }
    }

    #[test]
    fn a_path_is_named_by_its_first_segment() {
        for (text, roots) in [
            ("a::b::c(d)", vec!["a"]),
            ("a :: b", vec!["a"]),
            ("::a::b", vec!["a"]),
            ("return ::a::b", vec!["a"]),
            ("x.b::<c::D>()", vec!["c"]),
            ("x.b()", vec![]),
            ("0..a::B", vec!["a"]),
            ("x..a::B", vec!["a"]),
            ("r#a::b", vec!["a"]),
            ("{ let x: ::a::B = c; }", vec!["a"]),
        ] {
            assert_eq!(NamesFixture::paths(text), roots, "{text}");
        }
    }

    #[test]
    fn a_path_continues_after_its_type_arguments() {
        for (text, roots) in [
            ("a::<b>::c()", vec!["a", "b"]),
            ("a::<b::C>::d()", vec!["a", "b"]),
            ("a::b::<c>::d()", vec!["a", "c"]),
            ("a::<b<c>>::d()", vec!["a", "b", "c"]),
            ("a::<dyn Fn(b) -> c>::d()", vec!["a", "Fn", "b", "c"]),
            ("a::<(b<c>, e)>::d()", vec!["a", "b", "c", "e"]),
            ("a::<b, { c < e }>::d()", vec!["a", "b", "c", "e"]),
            ("a::<{ b.c }>::d()", vec!["a", "b"]),
            (
                "a::<[b; (c < e) as usize]>::d()",
                vec!["a", "b", "c", "e", "usize"],
            ),
            ("a::<b>()", vec![]),
            ("a::b::<c>()", vec!["a"]),
        ] {
            assert_eq!(NamesFixture::paths(text), roots, "{text}");
        }
    }

    #[test]
    fn a_qualified_path_is_named_by_its_type_and_its_trait() {
        for text in [
            "<a as b>::c()",
            "x + <a as b>::c()",
            "return <a as b>::c()",
            "{ x => <a as b>::c() }",
            "<a as b<D = e>>::c()",
            "<&'x a as b>::c()",
        ] {
            assert_eq!(NamesFixture::paths(text)[..2], ["a", "b"], "{text}");
        }
        assert_eq!(NamesFixture::paths("<a as b<D = e>>::c()"), ["a", "b", "e"]);
    }

    #[test]
    fn a_path_after_a_comparison_is_a_path_of_its_own() {
        for text in [
            "x > ::a::b",
            "x < y && z > ::a::b",
            "1 < y && z > ::a::b",
            "f() < y && z > ::a::b",
            "f(x < y && z > ::a::b)",
            "x << y > ::a::b",
            "x.await < y && z > ::a::b",
            "r#match < y && z > ::a::b",
            "|x| -> ::a::b { x }",
        ] {
            assert_eq!(NamesFixture::paths(text), ["a"], "{text}");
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
            let names = RustNames::in_code(text).expect("the text is Rust code");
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
            ("a<<b as c>::D>", vec!["a", "b", "c"]),
            ("(a<<b as c>::D>, e)", vec!["a", "b", "c", "e"]),
            ("a: ::b::C", vec!["a", "b"]),
        ] {
            assert_eq!(NamesFixture::types(text), names, "{text}");
        }
    }

    #[test]
    fn a_name_holds_its_second_segment() {
        for (text, second) in [("a::b::c", Some("b")), ("a::<c>::b", None), ("a::*", None)] {
            let names = RustNames::in_code(text).expect("the text is Rust code");
            let first = names.all().next().expect("the text holds a name");
            assert_eq!(first.second(), second, "{text}");
        }
    }

    #[test]
    fn a_text_that_ends_in_a_string_or_a_comment_is_refused() {
        for text in ["\"a", "a /* b", "r#\"a\""] {
            assert!(RustNames::in_code(text).is_err(), "{text}");
        }
    }
}
