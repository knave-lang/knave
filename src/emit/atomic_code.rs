use super::fragment::Code;

pub(super) struct AtomicCode;

impl AtomicCode {
    pub(super) fn of(code: Code) -> Code {
        if code.is_atomic() {
            code
        } else {
            code.parenthesized()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::AtomicCode;
    use crate::emit::fragment::{Code, Precedence};

    #[test]
    fn an_atom_stays_as_written() {
        assert_eq!(AtomicCode::of(Code::atom("rows")).text(), "rows");
    }

    #[test]
    fn an_operation_takes_parentheses() {
        let sum = Code::with("a + b", Precedence::Operator);
        assert_eq!(AtomicCode::of(sum).text(), "(a + b)");
    }
}
