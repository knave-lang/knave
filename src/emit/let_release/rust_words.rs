use knave_expand::mangle::NameMangler;
use rustc_hash::FxHashSet;

use super::whole_text::WholeText;
use crate::core::{RustTemplate, TextAuthor};
use crate::emit::template::Identifier;
use crate::types::{TypedBinder, TypedProgram};

#[derive(Default)]
pub struct RustWords<'t> {
    words: FxHashSet<&'t str>,
    has_unread_text: bool,
}

impl<'t> RustWords<'t> {
    const WILDCARD: &'static str = "_";
    const SEPARATOR: char = '_';

    pub fn read_template(&mut self, template: &'t RustTemplate) {
        if template.source.author == TextAuthor::Program {
            template.emitted_texts().for_each(|text| self.read(text));
        }
    }

    fn read(&mut self, rust: &'t str) {
        self.has_unread_text |= !WholeText::is_read_in(rust);
        let words = Identifier::all_in(rust).filter(|word| *word != Self::WILDCARD);
        for word in words {
            self.words.insert(word);
            self.words.extend(Self::without_shadowing_number(word));
        }
    }

    fn without_shadowing_number(word: &str) -> Option<&str> {
        let (name, number) = word.rsplit_once(Self::SEPARATOR)?;
        let is_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
        is_number.then_some(name)
    }

    pub fn naming(local: &TypedBinder, program: &TypedProgram) -> String {
        Self::spelling(program.bindings.get(local.binding).name())
    }

    fn spelling(local: &str) -> String {
        let rust_name = NameMangler::local(local);
        let word = rust_name.strip_prefix(Identifier::RAW_MARK);
        word.unwrap_or(&rust_name).to_string()
    }

    pub fn include(&self, word: &str) -> bool {
        self.has_unread_text || self.words.contains(word)
    }

    pub fn include_any_of(&self, words: &FxHashSet<String>) -> bool {
        self.has_unread_text || self.words.iter().any(|word| words.contains(*word))
    }
}

#[cfg(test)]
mod tests {
    use super::RustWords;

    struct WordFixture;

    impl WordFixture {
        fn may_name(rust: &str, local: &str) -> bool {
            let mut words = RustWords::default();
            words.read(rust);
            words.include(&RustWords::spelling(local))
        }
    }

    #[test]
    fn a_whole_word_names_a_local() {
        assert!(WordFixture::may_name("my_lock + 1", "my-lock"));
        assert!(WordFixture::may_name("format!(\"{{seen}}\")", "seen"));
        assert!(!WordFixture::may_name("my_lock + 1", "lock"));
    }

    #[test]
    fn a_word_with_the_number_of_a_shadowing_names_the_local() {
        assert!(WordFixture::may_name("**seen_2", "seen"));
        assert!(WordFixture::may_name("**seen_12", "seen"));
        assert!(WordFixture::may_name("**seen_2", "seen-2"));
        assert!(!WordFixture::may_name("**seen_all", "seen"));
        assert!(!WordFixture::may_name("**seen_", "seen"));
        assert!(!WordFixture::may_name("**seen2", "seen"));
    }

    #[test]
    fn a_raw_identifier_names_a_local_that_is_a_keyword() {
        assert!(WordFixture::may_name("**r#match", "match"));
        assert!(WordFixture::may_name("**r#match_2", "match"));
        assert!(WordFixture::may_name("{{ **r#match }}", "match"));
        assert!(!WordFixture::may_name("{{ **r#match }}", "loop"));
    }

    #[test]
    fn a_text_that_is_not_read_whole_may_name_each_local() {
        assert!(WordFixture::may_name("{0}; let extra = 5", "seen"));
        assert!(!WordFixture::may_name("{0} + 5", "seen"));
    }

    #[test]
    fn a_wildcard_names_no_local() {
        assert!(!WordFixture::may_name("Some(1).map_or(0, |_| 1)", "_"));
    }
}
