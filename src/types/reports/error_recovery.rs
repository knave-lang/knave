use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ty::Type;

#[derive(Default)]
pub(in crate::types) enum ErrorRecovery {
    #[default]
    StopAtAnError,
    PassOverErrors(FxHashMap<BindingId, PatternBinder>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::types) enum PatternBinder {
    Typed(Type),
    NamesACase,
}

impl ErrorRecovery {
    pub(in crate::types) fn passing_over_errors() -> Self {
        Self::PassOverErrors(FxHashMap::default())
    }

    pub(in crate::types) fn passes_over_errors(&self) -> bool {
        matches!(self, Self::PassOverErrors(_))
    }

    pub(in crate::types) fn note(&mut self, binding: BindingId, binder: PatternBinder) {
        if let Self::PassOverErrors(binders) = self {
            binders.insert(binding, binder);
        }
    }

    pub(in crate::types) fn binder(&self, binding: BindingId) -> Option<&PatternBinder> {
        match self {
            Self::StopAtAnError => None,
            Self::PassOverErrors(binders) => binders.get(&binding),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ErrorRecovery, PatternBinder};
    use crate::core::BindingId;
    use crate::types::ty::Type;

    #[test]
    fn a_check_that_stops_at_an_error_notes_no_binder() {
        let binding = BindingId::from_index(0);
        let mut recovery = ErrorRecovery::default();
        recovery.note(binding, PatternBinder::Typed(Type::unit()));
        assert_eq!(recovery.binder(binding), None);
    }
}
