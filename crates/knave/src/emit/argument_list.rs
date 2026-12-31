use super::fragment::{Code, Precedence};

pub(super) struct ArgumentList {
    arguments: Vec<Code>,
}

impl ArgumentList {
    pub(super) fn of(arguments: Vec<Code>) -> Self {
        Self { arguments }
    }

    pub(super) fn after(self, callee: Code) -> Code {
        let mut parts = vec![callee, Code::atom("(")];
        for (position, argument) in self.arguments.into_iter().enumerate() {
            if position > 0 {
                parts.push(Code::atom(", "));
            }
            parts.push(argument);
        }
        parts.push(Code::atom(")"));
        Code::joined(parts, Precedence::Atom)
    }
}

#[cfg(test)]
mod tests {
    use super::ArgumentList;
    use crate::emit::fragment::Code;

    #[test]
    fn a_call_separates_its_arguments_with_commas() {
        for (arguments, call) in [
            (vec![], "area()"),
            (vec!["a"], "area(a)"),
            (vec!["a", "b"], "area(a, b)"),
        ] {
            let arguments = arguments.into_iter().map(Code::atom).collect();
            let written = ArgumentList::of(arguments).after(Code::atom("area"));
            assert_eq!(written.text(), call);
        }
    }
}
