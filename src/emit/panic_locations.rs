use std::ops::Range;

use super::form_scan::FormScan;
use super::identifier::Identifier;
use super::panic_kinds::PanicKinds;

pub struct PanicLocations<'a> {
    code: &'a str,
    finished: Vec<Range<usize>>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PanicRange {
    pub range: Range<usize>,
    pub kinds: PanicKinds,
}

impl<'a> PanicLocations<'a> {
    pub fn new(code: &'a str) -> Self {
        Self {
            code,
            finished: Vec::new(),
        }
    }

    pub fn range_of(&mut self, written: Range<usize>) -> Option<PanicRange> {
        let range = self.with_grouping_parentheses(self.without_leading_whitespace(written));
        let operands_start = self.operands_start(&range);
        let operands = &self.finished[operands_start..];
        if range.is_empty() || operands == std::slice::from_ref(&range) {
            return None;
        }
        let kinds = FormScan::new(self.code, range.clone(), operands).panic_kinds();
        self.finished.truncate(operands_start);
        self.finished.push(range.clone());
        Some(PanicRange { range, kinds })
    }

    fn operands_start(&self, range: &Range<usize>) -> usize {
        let operands = self.finished.iter().rev();
        self.finished.len()
            - operands
                .take_while(|operand| operand.start >= range.start)
                .count()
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
                .is_some_and(|before| !Self::ends_a_callee(before))
    }

    fn ends_a_callee(before: &[u8]) -> bool {
        match before {
            [.., name, b'!'] => Identifier::is_part(*name),
            [.., last] => Identifier::is_part(*last) || b">)]}?".contains(last),
            [] => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::PanicLocations;
    use crate::emit::panic_kinds::PanicKinds;

    struct FinishedForms;

    impl FinishedForms {
        fn texts(code: &str, written: &[&str]) -> Vec<Option<String>> {
            let mut locations = PanicLocations::new(code);
            written
                .iter()
                .map(|text| locations.range_of(Self::range(code, text)))
                .map(|panic| panic.map(|panic| code[panic.range].to_string()))
                .collect()
        }

        fn last_kinds(code: &str, written: &[&str]) -> Option<PanicKinds> {
            let mut locations = PanicLocations::new(code);
            written
                .iter()
                .map(|text| locations.range_of(Self::range(code, text)))
                .last()
                .flatten()
                .map(|panic| panic.kinds)
        }

        fn range(code: &str, text: &str) -> Range<usize> {
            let start = code.find(text).expect("the code holds the text");
            start..start + text.len()
        }

        fn some(texts: &[&str]) -> Vec<Option<String>> {
            texts.iter().map(|text| Some(text.to_string())).collect()
        }
    }

    #[test]
    fn a_form_owns_only_the_text_outside_its_operands() {
        for (code, written, kinds) in [
            ("a / b < c", ["a / b", "a / b < c"], PanicKinds::NONE),
            ("a / b - c", ["a / b", "a / b - c"], PanicKinds::ARITHMETIC),
            ("f(a - b)", ["a - b", "f(a - b)"], PanicKinds::CALL),
        ] {
            assert_eq!(
                FinishedForms::last_kinds(code, &written),
                Some(kinds),
                "{code}"
            );
        }
    }

    #[test]
    fn a_form_that_emits_only_its_inner_form_has_no_range() {
        assert_eq!(
            FinishedForms::texts("a / b", &["a / b", "a / b"]),
            [Some("a / b".to_string()), None]
        );
    }

    #[test]
    fn a_range_starts_after_its_indentation() {
        assert_eq!(
            FinishedForms::texts("{\n    a / b", &["\n    a / b"]),
            FinishedForms::some(&["a / b"])
        );
    }

    #[test]
    fn grouping_parentheses_belong_to_the_operand_they_hold() {
        for (code, grouped) in [
            ("((a + b)).to_string()", "((a + b))"),
            ("!(a + b)", "(a + b)"),
            ("c && !(a + b)", "(a + b)"),
        ] {
            assert_eq!(
                FinishedForms::texts(code, &["a + b"]),
                FinishedForms::some(&[grouped])
            );
        }
    }

    #[test]
    fn a_grouped_form_keeps_the_kinds_of_the_text_in_its_parentheses() {
        for (code, form, kinds) in [
            ("2 * (a / b)", "a / b", PanicKinds::ARITHMETIC),
            ("-(a + b)", "a + b", PanicKinds::ARITHMETIC),
            ("(a - b).cmp(&0)", "a - b", PanicKinds::ARITHMETIC),
            ("2 * (f(a, b))", "f(a, b)", PanicKinds::CALL),
            ("!(a < b)", "a < b", PanicKinds::NONE),
        ] {
            assert_eq!(
                FinishedForms::last_kinds(code, &["a", "b", form]),
                Some(kinds),
                "{code}"
            );
        }
    }

    #[test]
    fn a_form_around_a_grouped_operand_keeps_only_its_own_kinds() {
        for (code, kinds) in [
            ("(a - b).cmp(&0)", PanicKinds::NONE),
            ("(a - b) * 2", PanicKinds::ARITHMETIC),
        ] {
            assert_eq!(
                FinishedForms::last_kinds(code, &["a", "b", "a - b", code]),
                Some(kinds),
                "{code}"
            );
        }
    }

    #[test]
    fn call_parentheses_belong_to_the_call() {
        for code in [
            "f(a + b)",
            "f::<T>(a + b)",
            "f()(a + b)",
            "v[0](a + b)",
            "g_(a + b)",
            "m!(a + b)",
        ] {
            assert_eq!(
                FinishedForms::texts(code, &["a + b"]),
                FinishedForms::some(&["a + b"])
            );
        }
    }
}
