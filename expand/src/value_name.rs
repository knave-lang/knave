pub struct ValueName {
    unguarded: String,
}

impl ValueName {
    pub(crate) const STRICT_KEYWORDS: [&str; 35] = [
        "as", "async", "await", "break", "const", "continue", "dyn", "else", "enum", "extern",
        "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type", "unsafe",
        "use", "where", "while",
    ];
    pub(crate) const RESERVED_KEYWORDS: [&str; 13] = [
        "abstract", "become", "box", "do", "final", "macro", "override", "priv", "try", "typeof",
        "unsized", "virtual", "yield",
    ];
    pub(crate) const NON_RAW_KEYWORDS: [&str; 4] = ["self", "Self", "super", "crate"];
    const WORD_SEPARATOR: char = '_';

    pub fn new(words: String) -> Self {
        Self { unguarded: words }
    }

    pub fn valid_start(name: String) -> String {
        if !name.starts_with(Self::starts_identifier) {
            format!("_{name}")
        } else {
            name
        }
    }

    fn starts_identifier(character: char) -> bool {
        character == '_' || unicode_ident::is_xid_start(character)
    }

    pub fn words(&self) -> &str {
        self.unguarded.trim_end_matches(Self::WORD_SEPARATOR)
    }

    pub fn guarded(self) -> String {
        let name = self.unguarded;
        if Self::NON_RAW_KEYWORDS.contains(&name.as_str()) {
            format!("{name}_")
        } else if Self::STRICT_KEYWORDS.contains(&name.as_str())
            || Self::RESERVED_KEYWORDS.contains(&name.as_str())
        {
            format!("r#{name}")
        } else {
            name
        }
    }
}

#[cfg(test)]
mod tests {
    use super::ValueName;

    #[test]
    fn the_words_of_a_name_end_without_a_separator() {
        assert_eq!(ValueName::new("name_".to_string()).words(), "name");
    }

    #[test]
    fn only_a_name_that_starts_no_identifier_takes_a_separator_first() {
        for (name, valid) in [
            ("2048_push", "_2048_push"),
            ("été_push", "été_push"),
            ("_push", "_push"),
        ] {
            assert_eq!(ValueName::valid_start(name.to_string()), valid);
        }
    }

    #[test]
    fn a_keyword_is_guarded_and_its_words_are_not() {
        let keyword = ValueName::new("type".to_string());
        assert_eq!(keyword.words(), "type");
        assert_eq!(keyword.guarded(), "r#type");
    }

    #[test]
    fn a_keyword_with_no_raw_form_takes_a_suffix() {
        assert_eq!(ValueName::new("self".to_string()).guarded(), "self_");
    }
}
