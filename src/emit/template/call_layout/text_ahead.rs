#[derive(Default)]
pub struct TextAhead {
    text: String,
}

impl TextAhead {
    pub const ARGUMENT: &'static str = "_";
    const STATEMENT_ENDS: [char; 3] = ['{', '}', ';'];
    const BINDING: &'static str = "let ";
    const DISCARD: &'static str = "let _ ";

    pub fn extend_with(&mut self, text: &str) {
        self.text.push_str(text);
    }

    pub fn is_within_braces(&self) -> bool {
        let depth = (self.text.chars()).fold(0_usize, |depth, character| match character {
            '{' => depth + 1,
            '}' => depth.saturating_sub(1),
            _ => depth,
        });
        depth > 0
    }

    pub fn may_name_a_borrow(&self) -> bool {
        self.binds_a_name() && !self.copies_out()
    }

    fn binds_a_name(&self) -> bool {
        (self.text.split(Self::STATEMENT_ENDS))
            .map(str::trim_start)
            .any(|statement| {
                statement.starts_with(Self::BINDING) && !statement.starts_with(Self::DISCARD)
            })
    }

    fn copies_out(&self) -> bool {
        let dereferenced = self.text.trim_end_matches('*');
        dereferenced.len() < self.text.len() && !dereferenced.ends_with('&')
    }
}

#[cfg(test)]
mod tests {
    use super::TextAhead;

    struct AheadFixture;

    impl AheadFixture {
        fn names(text: &str) -> bool {
            let mut ahead = TextAhead::default();
            ahead.extend_with(text);
            ahead.may_name_a_borrow()
        }
    }

    #[test]
    fn a_let_statement_may_name_a_borrow() {
        assert!(AheadFixture::names("{ let a = "));
        assert!(AheadFixture::names("{ f(); let a = _; g("));
    }

    #[test]
    fn a_discarded_value_names_nothing() {
        assert!(!AheadFixture::names("{ let _ = "));
    }

    #[test]
    fn a_text_with_no_let_statement_names_nothing() {
        assert!(!AheadFixture::names("{ outlet ("));
    }

    #[test]
    fn a_dereferenced_argument_is_copied_out() {
        assert!(!AheadFixture::names("{ let a = **"));
    }

    #[test]
    fn a_reborrowed_argument_may_be_named() {
        assert!(AheadFixture::names("{ let a = &*"));
    }

    #[test]
    fn a_closed_brace_ends_the_enclosure() {
        let mut ahead = TextAhead::default();
        ahead.extend_with("{ f(");
        assert!(ahead.is_within_braces());
        ahead.extend_with(") } + ");
        assert!(!ahead.is_within_braces());
    }
}
