pub struct Identifier<'a> {
    text: &'a str,
}

impl<'a> Identifier<'a> {
    pub fn ending(written: &'a str) -> Self {
        let start = written.len() - Self::trailing_length(written.as_bytes());
        Self {
            text: &written[start..],
        }
    }

    pub fn text(&self) -> &'a str {
        self.text
    }

    pub const fn leading_length(text: &[u8]) -> usize {
        let mut length = 0;
        while length < text.len() && Self::is_part(text[length]) {
            length += 1;
        }
        length
    }

    const fn trailing_length(text: &[u8]) -> usize {
        let mut length = 0;
        while length < text.len() && Self::is_part(text[text.len() - 1 - length]) {
            length += 1;
        }
        length
    }

    pub const fn is_part(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || byte == b'_' || Self::belongs_to_unicode_character(byte)
    }

    const fn belongs_to_unicode_character(byte: u8) -> bool {
        !byte.is_ascii()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identifier_ends_a_path() {
        assert_eq!(Identifier::ending("std::println").text(), "println");
    }

    #[test]
    fn a_unicode_letter_belongs_to_an_identifier() {
        assert_eq!(Identifier::ending("crate::étape").text(), "étape");
        assert_eq!(
            Identifier::leading_length("étape(".as_bytes()),
            "étape".len()
        );
    }

    #[test]
    fn a_whole_text_may_be_one_identifier() {
        assert_eq!(Identifier::ending("name").text(), "name");
        assert_eq!(Identifier::leading_length(b"name"), 4);
    }
}
