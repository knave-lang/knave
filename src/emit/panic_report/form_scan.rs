use std::ops::Range;

use super::form_piece::FormPiece;
use super::panic_kinds::PanicKinds;
use super::quoted_text::QuotedText;
use super::type_argument_list::TypeArgumentList;
use crate::emit::template::Identifier;

pub struct FormScan<'a> {
    code: &'a [u8],
    operands: std::slice::Iter<'a, Range<usize>>,
    form: Range<usize>,
    offset: usize,
    follows_an_operand: bool,
}

impl<'a> FormScan<'a> {
    pub fn new(code: &'a str, form: Range<usize>, operands: &'a [Range<usize>]) -> Self {
        Self {
            code: code.as_bytes(),
            operands: operands.iter(),
            offset: form.start,
            form,
            follows_an_operand: false,
        }
    }

    pub fn panic_kinds(mut self) -> PanicKinds {
        self.skip_while(|byte| byte == b'(');
        let mut kinds = self.kinds_at_the_start();
        loop {
            self.skip_words();
            match self.next_piece() {
                FormPiece::End => return kinds,
                FormPiece::Arithmetic => return kinds.with(PanicKinds::ARITHMETIC),
                FormPiece::Index => {
                    kinds = kinds.with(PanicKinds::INDEX);
                    self.skip_brackets();
                }
                FormPiece::Other => self.skip_piece(),
            }
        }
    }

    fn next_piece(&self) -> FormPiece {
        let rest = self.text_before_the_next_operand();
        match rest {
            [] if self.operands.as_slice().is_empty() => FormPiece::End,
            [b'{' | b';' | b',' | b'=', ..] => FormPiece::End,
            _ if self.follows_an_operand => FormPiece::after_an_operand(rest),
            _ => FormPiece::Other,
        }
    }

    fn skip_piece(&mut self) {
        match self.text_before_the_next_operand() {
            [] => self.skip_operand(),
            [b'(' | b'[', ..] => self.skip_brackets(),
            [b':', b':', b'<', ..] => self.skip_type_arguments(),
            [b'"' | b'\'', ..] => self.skip_quoted(),
            [byte, ..] => {
                self.follows_an_operand = b"?)".contains(byte);
                self.offset += 1;
            }
        }
    }

    fn kinds_at_the_start(&self) -> PanicKinds {
        match self.operands.as_slice() {
            [leading, ..]
                if leading.start == self.offset && self.code.get(leading.end) != Some(&b'(') =>
            {
                PanicKinds::NONE
            }
            _ => PanicKinds::CALL,
        }
    }

    fn text_before_the_next_operand(&self) -> &'a [u8] {
        let end = (self.operands.as_slice().first()).map_or(self.form.end, |next| next.start);
        self.code.get(self.offset..end).unwrap_or_default()
    }

    fn skip_words(&mut self) {
        let start = self.offset;
        self.skip_while(|byte| Identifier::is_part(byte) || byte.is_ascii_whitespace());
        let words = &self.code[start..self.offset];
        self.follows_an_operand |= !words.trim_ascii().is_empty();
    }

    fn skip_while(&mut self, accepts: impl Fn(u8) -> bool) {
        let text = self.text_before_the_next_operand();
        let end = text.iter().position(|byte| !accepts(*byte));
        self.offset += end.unwrap_or(text.len());
    }

    fn skip_operand(&mut self) {
        self.offset = self
            .operands
            .next()
            .map_or(self.form.end, |operand| operand.end);
        self.follows_an_operand = true;
    }

    fn skip_brackets(&mut self) {
        let mut depth = 0;
        loop {
            self.skip_while(|byte| !b"()[]{}\"'".contains(&byte));
            match self.text_before_the_next_operand() {
                [] if self.operands.as_slice().is_empty() => break,
                [] => self.skip_operand(),
                [b'"' | b'\'', ..] => self.skip_quoted(),
                [b'(' | b'[' | b'{', ..] => {
                    depth += 1;
                    self.offset += 1;
                }
                _ => {
                    depth -= 1;
                    self.offset += 1;
                }
            }
            if depth == 0 {
                break;
            }
        }
        self.follows_an_operand = true;
    }

    fn skip_type_arguments(&mut self) {
        self.offset += TypeArgumentList::length_at_the_start_of(self.rest());
        self.follows_an_operand = true;
    }

    fn skip_quoted(&mut self) {
        self.offset += QuotedText::length_at_the_start_of(self.rest());
        self.follows_an_operand = true;
    }

    fn rest(&self) -> &'a [u8] {
        &self.code[self.offset..self.form.end]
    }
}

#[cfg(test)]
mod tests {
    use super::FormScan;
    use crate::emit::panic_report::panic_kinds::PanicKinds;

    struct ScannedForm;

    impl ScannedForm {
        fn kinds(code: &str, operands: &[&str]) -> PanicKinds {
            let operands: Vec<_> = operands
                .iter()
                .map(|operand| {
                    let start = code.find(operand).expect("the form holds the operand");
                    start..start + operand.len()
                })
                .collect();
            FormScan::new(code, 0..code.len(), &operands).panic_kinds()
        }
    }

    #[test]
    fn an_arithmetic_operator_starts_at_its_left_operand() {
        for code in [
            "a + b",
            "a - b",
            "a * b",
            "a / b",
            "a % b",
            "a << b",
            "a >> b",
            "a += b",
            "a.len() as i64 / b",
            "a.sum::<i64>() / b",
            "a.map(|c| -> D { c }) - b",
            "a.get::<fn() -> i64>() - b",
            "a.find(')') - b",
            "a.find('(') - b",
            "a.map(|c: &'a str| c) - b",
            "a.find('\\'') - b",
            "a.find('\\\"') - b",
            "a.find(\"(\\\"\") - b",
            "a? - b",
        ] {
            assert_eq!(
                ScannedForm::kinds(code, &["a", "b"]),
                PanicKinds::ARITHMETIC,
                "{code}"
            );
        }
    }

    #[test]
    fn a_form_without_arithmetic_of_its_own_starts_no_panic_at_its_left_operand() {
        for code in [
            "a < b",
            "a > b",
            "a <= b",
            "a >= b",
            "a == b",
            "a != b",
            "a && b",
            "a || b",
            "a..b",
            "a..1 + b",
            "a = b",
            "a, b",
            "a; b",
            "a < 1 + b",
            "a.join(b)",
            "a.max(1 + b)",
        ] {
            assert_eq!(
                ScannedForm::kinds(code, &["a", "b"]),
                PanicKinds::NONE,
                "{code}"
            );
        }
    }

    #[test]
    fn brackets_after_an_operand_index_it() {
        assert_eq!(ScannedForm::kinds("a[b]", &["a", "b"]), PanicKinds::INDEX);
        assert_eq!(
            ScannedForm::kinds("a[b as usize] / 2", &["a", "b"]),
            PanicKinds::INDEX.with(PanicKinds::ARITHMETIC)
        );
        assert_eq!(ScannedForm::kinds("[a, b]", &["a", "b"]), PanicKinds::CALL);
        assert_eq!(
            ScannedForm::kinds("vec![a, b]", &["a", "b"]),
            PanicKinds::CALL
        );
    }

    #[test]
    fn a_form_that_writes_its_own_start_may_call() {
        for code in [
            "f(a)",
            "-a",
            "!a",
            "&*a",
            "{ a - 1 }",
            "fn f(a) -> i64 { 1 }",
            "\"1 - 2\".find(a)",
        ] {
            assert_eq!(ScannedForm::kinds(code, &["a"]), PanicKinds::CALL, "{code}");
        }
        assert_eq!(ScannedForm::kinds("a(1)", &["a"]), PanicKinds::CALL);
        assert_eq!(
            ScannedForm::kinds("1 - a", &["a"]),
            PanicKinds::CALL.with(PanicKinds::ARITHMETIC)
        );
    }

    #[test]
    fn parentheses_that_open_a_form_hold_its_own_text() {
        for (code, kinds) in [
            ("(a + b)", PanicKinds::ARITHMETIC),
            ("((a + b))", PanicKinds::ARITHMETIC),
            ("(a + b).abs()", PanicKinds::ARITHMETIC),
            ("(a as i64) / b", PanicKinds::ARITHMETIC),
            ("(a)[b]", PanicKinds::INDEX),
            ("(a < b)", PanicKinds::NONE),
            ("(f(a, b))", PanicKinds::CALL),
            ("(-a).max(b)", PanicKinds::CALL),
        ] {
            assert_eq!(ScannedForm::kinds(code, &["a", "b"]), kinds, "{code}");
        }
    }

    #[test]
    fn text_that_quotes_an_operand_or_ends_inside_a_quote_is_scanned_to_the_end() {
        for code in ["f(\"a\", a)", "f(r#\"\" (a\"#)", "f('a, \"a", "f::<a"] {
            assert_eq!(ScannedForm::kinds(code, &["a"]), PanicKinds::CALL, "{code}");
        }
    }
}
