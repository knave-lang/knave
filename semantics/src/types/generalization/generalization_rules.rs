use std::rc::Rc;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::types::generic_registry::LiteralOrigin;
use crate::types::literal_parameters::LiteralParameters;
use crate::types::traits::TraitInclusions;
use crate::types::ty::{Bound, TypeVar};
use crate::types::unifier::LiteralKind;

pub(in crate::types) struct GeneralizationRules {
    pinnable: FxHashSet<TypeVar>,
    literal_parameters: LiteralParameters,
    inclusions: Rc<TraitInclusions>,
    disputed: FxHashMap<TypeVar, Bound>,
}

impl GeneralizationRules {
    pub(in crate::types) fn new(
        pinnable: FxHashSet<TypeVar>,
        literal_parameters: LiteralParameters,
        inclusions: Rc<TraitInclusions>,
    ) -> Self {
        Self {
            pinnable,
            literal_parameters,
            inclusions,
            disputed: FxHashMap::default(),
        }
    }

    pub(in crate::types) fn keeping_disputed(self, disputed: FxHashMap<TypeVar, Bound>) -> Self {
        Self { disputed, ..self }
    }

    pub(in crate::types) fn disputed_bound(&self, var: TypeVar) -> Option<&Bound> {
        self.disputed.get(&var)
    }

    pub(in crate::types) fn literal_origin(
        &self,
        var: TypeVar,
        literal: LiteralKind,
    ) -> LiteralOrigin {
        if self.disputed.contains_key(&var) {
            LiteralOrigin::Disputed(literal)
        } else {
            LiteralOrigin::Open(literal)
        }
    }

    pub(in crate::types) fn generic_bounds(&self, bounds: Vec<Bound>) -> Vec<Bound> {
        self.inclusions.generic_bounds(bounds)
    }

    pub(in crate::types) fn defaults_literal(&self, var: TypeVar) -> bool {
        match self.literal_parameters {
            LiteralParameters::Default => self.disputed_bound(var).is_none(),
            LiteralParameters::KeepPinnableOpen => !self.pinnable.contains(&var),
            LiteralParameters::KeepEveryOneOpen => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use crate::types::generalization::generalization_fixture::GeneralizationFixture;
    use crate::types::literal_parameters::LiteralParameters;

    #[test]
    fn a_pinnable_literal_is_defaulted_when_literal_parameters_default() {
        let mut fixture = GeneralizationFixture::new();
        let var = fixture.literal_var();
        let rules = GeneralizationFixture::rules(&[var], LiteralParameters::Default);
        assert!(rules.defaults_literal(var));
    }

    #[test]
    fn a_pinnable_literal_stays_open_when_pinnable_ones_are_kept_open() {
        let mut fixture = GeneralizationFixture::new();
        let var = fixture.literal_var();
        let rules = GeneralizationFixture::rules(&[var], LiteralParameters::KeepPinnableOpen);
        assert!(!rules.defaults_literal(var));
    }

    #[test]
    fn a_literal_nothing_pins_is_defaulted() {
        let mut fixture = GeneralizationFixture::new();
        let var = fixture.literal_var();
        let rules = GeneralizationFixture::rules(&[], LiteralParameters::KeepPinnableOpen);
        assert!(rules.defaults_literal(var));
    }

    #[test]
    fn a_disputed_literal_is_not_defaulted() {
        let mut fixture = GeneralizationFixture::new();
        let (disputed, agreed) = (fixture.literal_var(), fixture.literal_var());
        let rules = GeneralizationFixture::rules(&[], LiteralParameters::Default).keeping_disputed(
            FxHashMap::from_iter([(disputed, fixture.bound_of("contains", None))]),
        );
        assert!(!rules.defaults_literal(disputed));
        assert!(rules.defaults_literal(agreed));
    }

    #[test]
    fn a_literal_nothing_pins_stays_open_when_every_one_is_kept_open() {
        let rules = GeneralizationFixture::rules(&[], LiteralParameters::KeepEveryOneOpen);
        assert!(!rules.defaults_literal(GeneralizationFixture::new().var()));
    }
}
