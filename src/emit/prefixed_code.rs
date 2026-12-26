use super::fragment::{Code, Precedence};

pub(super) struct PrefixedCode;

impl PrefixedCode {
    pub(super) fn of(prefix: &str, value: Code) -> Code {
        if prefix.is_empty() {
            return value;
        }
        let value = if matches!(value.precedence, Precedence::Operator | Precedence::Block) {
            value.parenthesized()
        } else {
            value
        };
        Code::joined_outside_delimiters(vec![Code::atom(prefix), value], Precedence::Prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::PrefixedCode;
    use crate::emit::fragment::{Code, Precedence};

    #[test]
    fn a_prefix_takes_an_atom_as_written_and_an_operation_in_parentheses() {
        let sum = Code::with("a + b", Precedence::Operator);
        assert_eq!(PrefixedCode::of("&", Code::atom("rows")).text(), "&rows");
        assert_eq!(PrefixedCode::of("&", sum).text(), "&(a + b)");
    }

    #[test]
    fn an_empty_prefix_leaves_an_operation_without_parentheses() {
        let cast = Code::with("rows as &[_]", Precedence::Operator);
        assert_eq!(PrefixedCode::of("", cast).text(), "rows as &[_]");
    }
}
