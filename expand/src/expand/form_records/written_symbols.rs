use crate::reader::{Form, FormKind, Symbol};

pub(in crate::expand) struct WrittenSymbols;

impl WrittenSymbols {
    pub(in crate::expand) fn anywhere_in(parts: &[Form]) -> Vec<&Symbol> {
        parts.iter().flat_map(Self::of).collect()
    }

    fn of(part: &Form) -> Vec<&Symbol> {
        match part.kind() {
            FormKind::Symbol(symbol) => vec![symbol],
            FormKind::List(items) => Self::anywhere_in(items),
            FormKind::Number(_) | FormKind::String(_) => Vec::new(),
        }
    }
}
