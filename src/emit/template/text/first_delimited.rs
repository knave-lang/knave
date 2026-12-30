use super::literal::Literal;
use super::nesting::{Depth, Nesting};

#[derive(Default)]
pub(in crate::emit::template::text) struct FirstDelimited {
    nesting: Depth,
    closed: bool,
    end: Option<usize>,
}

impl FirstDelimited {
    pub fn end(self) -> Option<usize> {
        self.end
    }
}

impl<'a> Nesting<'a> for FirstDelimited {
    fn open(&mut self, called_after: Option<&'a str>) {
        self.nesting.open(called_after);
    }

    fn close(&mut self) {
        self.nesting.close();
        self.closed |= self.nesting.depth() == 0;
    }

    fn depth(&self) -> usize {
        self.nesting.depth()
    }

    fn reach(&mut self, _text: &'a str, position: usize, _literal: Literal) {
        if self.closed {
            self.end.get_or_insert(position);
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::emit::template::text::RustText;

    struct DelimitedCase;

    impl DelimitedCase {
        fn first(text: &str) -> Option<&str> {
            RustText::new(text)
                .first_delimited_end()
                .map(|end| &text[..end])
        }
    }

    #[test]
    fn ends_after_the_delimiter_that_closes_the_first() {
        assert_eq!(DelimitedCase::first("{ a[0] }[1]"), Some("{ a[0] }"));
        assert_eq!(DelimitedCase::first("{ a }"), Some("{ a }"));
    }

    #[test]
    fn passes_over_a_brace_in_a_literal() {
        assert_eq!(DelimitedCase::first("{ \"}\" }[0]"), Some("{ \"}\" }"));
        assert_eq!(DelimitedCase::first("{ '}' }[0]"), Some("{ '}' }"));
    }

    #[test]
    fn finds_no_end_without_a_closed_delimiter() {
        assert_eq!(DelimitedCase::first("a + b"), None);
        assert_eq!(DelimitedCase::first("{ a"), None);
    }
}
