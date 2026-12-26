#[derive(Clone, Copy)]
pub(super) struct StandardMacro {
    name: &'static str,
    evaluated_arguments: usize,
}

impl StandardMacro {
    const LEAVING: [&'static str; 4] = ["panic", "todo", "unimplemented", "unreachable"];
    const ALL: [Self; 21] = [
        Self::evaluating_each_argument("addr_of"),
        Self::evaluating_each_argument("addr_of_mut"),
        Self::evaluating_each_argument("dbg"),
        Self::evaluating_each_argument("eprint"),
        Self::evaluating_each_argument("eprintln"),
        Self::evaluating_each_argument("format"),
        Self::evaluating_each_argument("format_args"),
        Self::evaluating_each_argument("panic"),
        Self::evaluating_each_argument("pin"),
        Self::evaluating_each_argument("print"),
        Self::evaluating_each_argument("println"),
        Self::evaluating_each_argument("todo"),
        Self::evaluating_each_argument("unimplemented"),
        Self::evaluating_each_argument("unreachable"),
        Self::evaluating_each_argument("vec"),
        Self::evaluating_each_argument("write"),
        Self::evaluating_each_argument("writeln"),
        Self::evaluating_the_first("assert", 1),
        Self::evaluating_the_first("assert_eq", 2),
        Self::evaluating_the_first("assert_ne", 2),
        Self::evaluating_the_first("matches", 1),
    ];

    const fn evaluating_each_argument(name: &'static str) -> Self {
        Self::evaluating_the_first(name, usize::MAX)
    }

    const fn evaluating_the_first(name: &'static str, evaluated_arguments: usize) -> Self {
        Self {
            name,
            evaluated_arguments,
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        (Self::ALL.into_iter()).find(|standard| standard.name == name)
    }

    pub fn evaluated_arguments(self) -> usize {
        self.evaluated_arguments
    }

    pub fn evaluates_each_argument(self) -> bool {
        self.evaluated_arguments == usize::MAX
    }

    pub fn leaves(self) -> bool {
        Self::LEAVING.contains(&self.name)
    }
}

#[cfg(test)]
mod tests {
    use super::StandardMacro;

    #[test]
    fn an_assertion_evaluates_its_condition_and_not_its_message() {
        let evaluated = |name| StandardMacro::named(name).map(StandardMacro::evaluated_arguments);
        assert_eq!(evaluated("assert"), Some(1));
        assert_eq!(evaluated("assert_eq"), Some(2));
        assert_eq!(evaluated("debug_assert"), None);
    }

    #[test]
    fn a_macro_that_panics_leaves() {
        let leaves = |name| StandardMacro::named(name).is_some_and(StandardMacro::leaves);
        assert!(leaves("panic"));
        assert!(!leaves("println"));
    }
}
