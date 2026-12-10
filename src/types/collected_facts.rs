use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::checking_facts::CheckingFacts;
use crate::core::{BindingId, TypeExpr};
use crate::source::Span;

#[derive(Default)]
pub(super) struct CollectedFacts {
    pub(super) type_arities: FxHashMap<BindingId, usize>,
    pub(super) signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
    pub(super) single_field_readers: FxHashMap<BindingId, Rc<str>>,
    pub(super) copy_trait: Option<BindingId>,
    pub(super) string_view: Option<BindingId>,
    pub(super) synthetic_bindings: FxHashSet<BindingId>,
    pub(super) checking_facts: CheckingFacts,
}

impl CollectedFacts {
    pub(super) fn type_arity(&self, binding: BindingId) -> usize {
        self.type_arities.get(&binding).copied().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::CollectedFacts;
    use crate::core::BindingId;

    const PAIR: BindingId = BindingId::from_index(0);
    const PAIR_ARITY: usize = 2;

    #[test]
    fn a_recorded_type_has_its_arity() {
        let mut facts = CollectedFacts::default();
        facts.type_arities.insert(PAIR, PAIR_ARITY);
        assert_eq!(facts.type_arity(PAIR), PAIR_ARITY);
    }

    #[test]
    fn an_unrecorded_type_takes_no_arguments() {
        assert_eq!(CollectedFacts::default().type_arity(PAIR), 0);
    }
}
