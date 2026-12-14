use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use super::body_held_types::BodyHeldTypes;
use super::checking_facts::CheckingFacts;
use super::literal_state::LiteralState;
use super::ty::Type;
use super::unifier::Unifier;
use crate::core::{BindingId, TypeExpr};
use crate::expand::MacroCallLookup;
use crate::source::Span;

pub(super) struct CollectedFacts {
    pub(super) type_arities: FxHashMap<BindingId, usize>,
    pub(super) signatures: FxHashMap<BindingId, (TypeExpr, Span)>,
    pub(super) single_field_readers: FxHashMap<BindingId, Rc<str>>,
    pub(super) copy_trait: Option<BindingId>,
    pub(super) synthetic_bindings: FxHashSet<BindingId>,
    pub(super) checking_facts: CheckingFacts,
    pub(super) call_origins: Rc<dyn MacroCallLookup>,
    pub(super) literals: LiteralState,
    pub(super) body_held_types: BodyHeldTypes,
}

impl CollectedFacts {
    pub(super) fn fresh_arguments(&self, owner: BindingId, unifier: &mut Unifier) -> Vec<Type> {
        let arity = self.type_arities.get(&owner).copied().unwrap_or_default();
        (0..arity).map(|_| unifier.fresh()).collect()
    }

    pub(super) fn macro_name(&self, span: Span) -> Option<Rc<str>> {
        Some(self.call_origins.introducing_macro(span)?.name)
    }
}

impl Default for CollectedFacts {
    fn default() -> Self {
        Self {
            type_arities: FxHashMap::default(),
            signatures: FxHashMap::default(),
            single_field_readers: FxHashMap::default(),
            copy_trait: None,
            synthetic_bindings: FxHashSet::default(),
            checking_facts: CheckingFacts::default(),
            call_origins: <dyn MacroCallLookup>::empty(),
            literals: LiteralState::default(),
            body_held_types: BodyHeldTypes::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::CollectedFacts;
    use crate::core::BindingId;
    use crate::expand::{MacroCallLookup, MacroOrigin};
    use crate::source::{SourceId, Span};
    use crate::types::unifier::Unifier;

    const PAIR: BindingId = BindingId::from_index(0);
    const PAIR_ARITY: usize = 2;

    struct OneMacroCall {
        origin: MacroOrigin,
    }

    impl MacroCallLookup for OneMacroCall {
        fn introducing_macro(&self, span: Span) -> Option<MacroOrigin> {
            (span == self.origin.call_site).then(|| self.origin.clone())
        }

        fn enclosing(&self, _span: Span) -> Option<MacroOrigin> {
            None
        }
    }

    struct MacroNameFixture {
        facts: CollectedFacts,
    }

    impl MacroNameFixture {
        const MACRO: &str = "unless";

        fn new() -> Self {
            let origin = MacroOrigin {
                name: Rc::from(Self::MACRO),
                defined: Self::span(0),
                call_site: Self::call_site(),
                through_prelude: false,
                in_project: true,
            };
            let facts = CollectedFacts {
                call_origins: Rc::new(OneMacroCall { origin }),
                ..CollectedFacts::default()
            };
            Self { facts }
        }

        fn call_site() -> Span {
            Self::span(10)
        }

        fn span(start: usize) -> Span {
            Span::new(SourceId::new(0), start..start + 1)
        }
    }

    #[test]
    fn a_span_a_macro_introduced_is_named_by_that_macro() {
        let fixture = MacroNameFixture::new();
        let name = fixture.facts.macro_name(MacroNameFixture::call_site());
        assert_eq!(name.as_deref(), Some(MacroNameFixture::MACRO));
    }

    #[test]
    fn a_span_no_macro_introduced_has_no_macro_name() {
        let fixture = MacroNameFixture::new();
        assert!(
            fixture
                .facts
                .macro_name(MacroNameFixture::span(20))
                .is_none()
        );
    }

    #[test]
    fn a_recorded_type_takes_a_fresh_argument_per_parameter() {
        let mut facts = CollectedFacts::default();
        facts.type_arities.insert(PAIR, PAIR_ARITY);
        let arguments = facts.fresh_arguments(PAIR, &mut Unifier::default());
        assert_eq!(arguments.len(), PAIR_ARITY);
    }

    #[test]
    fn an_unrecorded_type_takes_no_arguments() {
        let arguments = CollectedFacts::default().fresh_arguments(PAIR, &mut Unifier::default());
        assert!(arguments.is_empty());
    }
}
