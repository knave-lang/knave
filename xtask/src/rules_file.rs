use knave_expand::format::MarkdownFence;

pub struct RulesFile {
    relative: String,
    text: String,
}

impl RulesFile {
    pub fn new(relative: String, text: String) -> Self {
        Self { relative, text }
    }

    pub fn relative(&self) -> &str {
        &self.relative
    }

    pub fn word_count(&self) -> usize {
        self.text.split_whitespace().count()
    }

    pub fn longest_line_length(&self) -> usize {
        MarkdownFence::lines_outside(&self.text)
            .map(|line| line.chars().count())
            .max()
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::RulesFile;

    struct RulesText;

    impl RulesText {
        fn longest_line_length(text: &str) -> usize {
            RulesFile::new("docs/language/loans.md".to_string(), text.to_string())
                .longest_line_length()
        }
    }

    #[test]
    fn a_line_inside_a_code_block_does_not_count() {
        assert_eq!(
            RulesText::longest_line_length(
                "ab\n\n  ```rust long info\n  a long line\n  ```\n\nabc\n"
            ),
            3
        );
    }

    #[test]
    fn a_line_after_a_code_block_counts() {
        assert_eq!(RulesText::longest_line_length("```\na\n```\nabcd\n"), 4);
    }

    #[test]
    fn a_line_after_a_code_span_that_starts_a_line_counts() {
        assert_eq!(RulesText::longest_line_length("```a```\n\nabcdefgh\n"), 8);
    }

    #[test]
    fn a_line_after_a_code_block_that_shows_a_shorter_fence_counts() {
        assert_eq!(
            RulesText::longest_line_length("````\n```\n````\nabcdefgh\n"),
            8
        );
    }

    #[test]
    fn an_empty_file_has_no_line() {
        assert_eq!(RulesText::longest_line_length(""), 0);
    }
}
