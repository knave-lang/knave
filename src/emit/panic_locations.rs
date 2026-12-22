use std::ops::Range;

pub struct PanicLocations<'a> {
    code: &'a str,
    finished: Vec<Range<usize>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PanicKind {
    Arithmetic,
    Other,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PanicRange {
    pub range: Range<usize>,
    pub kind: PanicKind,
}

impl<'a> PanicLocations<'a> {
    const ARITHMETIC_OPERATORS: &'static [u8] = b"+-*/%<>";
    const CALL: u8 = b'(';

    pub fn new(code: &'a str) -> Self {
        Self {
            code,
            finished: Vec::new(),
        }
    }

    pub fn own_range(&mut self, written: Range<usize>) -> Option<PanicRange> {
        let grouped = self.with_grouping_parentheses(self.without_leading_whitespace(written));
        let own = match self.take_leading_operand(&grouped) {
            Some(operand) => self.range_beside(&operand, &grouped),
            None => PanicRange {
                range: grouped.clone(),
                kind: PanicKind::Other,
            },
        };
        self.finished.push(grouped);
        (!own.range.is_empty()).then_some(own)
    }

    fn range_beside(&self, operand: &Range<usize>, whole: &Range<usize>) -> PanicRange {
        let following = self.code.as_bytes()[operand.end..whole.end].trim_ascii_start();
        let next = following.first();
        if next.is_some_and(|next| Self::ARITHMETIC_OPERATORS.contains(next)) {
            PanicRange {
                range: whole.clone(),
                kind: PanicKind::Arithmetic,
            }
        } else if next == Some(&Self::CALL) {
            PanicRange {
                range: whole.clone(),
                kind: PanicKind::Other,
            }
        } else {
            PanicRange {
                range: operand.end..whole.end,
                kind: PanicKind::Other,
            }
        }
    }

    fn without_leading_whitespace(&self, range: Range<usize>) -> Range<usize> {
        let text = &self.code.as_bytes()[range.clone()];
        range.end - text.trim_ascii_start().len()..range.end
    }

    fn with_grouping_parentheses(&self, mut range: Range<usize>) -> Range<usize> {
        while self.is_grouped(&range) {
            range = range.start - 1..range.end + 1;
        }
        range
    }

    fn is_grouped(&self, range: &Range<usize>) -> bool {
        let bytes = self.code.as_bytes();
        bytes.get(range.end) == Some(&b')')
            && bytes[..range.start]
                .strip_suffix(b"(")
                .is_some_and(|before| !before.last().is_some_and(|byte| Self::ends_callee(*byte)))
    }

    fn ends_callee(byte: u8) -> bool {
        !byte.is_ascii() || byte.is_ascii_alphanumeric() || b"_>)]}!?".contains(&byte)
    }

    fn take_leading_operand(&mut self, range: &Range<usize>) -> Option<Range<usize>> {
        let mut leading = None;
        while let Some(child) = self.finished.pop_if(|child| child.start >= range.start) {
            leading = Some(child);
        }
        leading.filter(|child| child.start == range.start)
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::{PanicKind, PanicLocations};

    struct OwnText;

    impl OwnText {
        fn of(code: &str, written: &[&str]) -> Vec<Option<String>> {
            let mut locations = PanicLocations::new(code);
            written
                .iter()
                .map(|text| locations.own_range(Self::range_of(code, text)))
                .map(|own| own.map(|own| code[own.range].to_string()))
                .collect()
        }

        fn kind_beside(operand: &str, code: &str) -> Option<PanicKind> {
            let mut locations = PanicLocations::new(code);
            locations.own_range(Self::range_of(code, operand));
            locations
                .own_range(Self::range_of(code, code))
                .map(|own| own.kind)
        }

        fn range_of(code: &str, text: &str) -> Range<usize> {
            let start = code.find(text).expect("the code holds the text");
            start..start + text.len()
        }

        fn some(texts: &[&str]) -> Vec<Option<String>> {
            texts.iter().map(|text| Some(text.to_string())).collect()
        }
    }

    #[test]
    fn an_operation_starts_where_its_left_operand_starts() {
        for operation in [
            "a + b", "a - b", "a * b", "a / b", "a % b", "a << b", "a(b)",
        ] {
            assert_eq!(
                OwnText::of(operation, &["a", "b", operation]),
                OwnText::some(&["a", "b", operation])
            );
        }
    }

    #[test]
    fn only_an_operator_makes_a_range_arithmetic() {
        assert_eq!(
            OwnText::kind_beside("a", "a + b"),
            Some(PanicKind::Arithmetic)
        );
        assert_eq!(OwnText::kind_beside("a", "a(b)"), Some(PanicKind::Other));
        assert_eq!(OwnText::kind_beside("a", "a[b]"), Some(PanicKind::Other));
        assert_eq!(OwnText::kind_beside("b", "a + b"), Some(PanicKind::Other));
    }

    #[test]
    fn a_method_call_starts_after_its_receiver() {
        assert_eq!(
            OwnText::of("v[9].len()", &["v", "9", "v[9]", "v[9].len()"]),
            OwnText::some(&["v", "9", "[9]", ".len()"])
        );
    }

    #[test]
    fn a_statement_list_starts_after_its_first_statement() {
        assert_eq!(
            OwnText::of("f(x); g()", &["f(x)", "f(x); g()"]),
            OwnText::some(&["f(x)", "; g()"])
        );
    }

    #[test]
    fn a_form_that_emits_only_its_inner_form_has_no_range() {
        assert_eq!(
            OwnText::of("a / b", &["a / b", "a / b"]),
            [Some("a / b".to_string()), None]
        );
    }

    #[test]
    fn a_range_starts_after_its_indentation() {
        assert_eq!(
            OwnText::of("{\n    a / b", &["\n    a / b"]),
            OwnText::some(&["a / b"])
        );
    }

    #[test]
    fn grouping_parentheses_belong_to_the_operand_they_hold() {
        assert_eq!(
            OwnText::of("((a + b)).to_string()", &["a + b", "((a + b)).to_string()"]),
            OwnText::some(&["((a + b))", ".to_string()"])
        );
    }

    #[test]
    fn call_parentheses_belong_to_the_call() {
        for code in [
            "f(a + b)",
            "f::<T>(a + b)",
            "f()(a + b)",
            "v[0](a + b)",
            "g_(a + b)",
        ] {
            assert_eq!(OwnText::of(code, &["a + b"]), OwnText::some(&["a + b"]));
        }
    }
}
