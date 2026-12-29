use super::emitted_value::EmittedValue;
use super::lent_temporaries::LentTemporaries;
use super::lifted_value::LiftedValue;
use super::locals::LocalNames;
use super::owner_rules::OwnerRules;
use super::released_temporaries::{BoundNames, EarlyReleases};
use crate::types::TypedExpr;

pub struct ScopedLifts<'p> {
    rules: OwnerRules<'p>,
    releases: EarlyReleases,
}

impl<'p> ScopedLifts<'p> {
    pub fn new(rules: OwnerRules<'p>) -> Self {
        Self {
            releases: EarlyReleases::of_the_definition(&rules),
            rules,
        }
    }

    pub fn rules(&self) -> &OwnerRules<'p> {
        &self.rules
    }

    pub fn enter(&mut self, value: &TypedExpr) -> EarlyReleases {
        let within = self.releases.within(value, &self.rules);
        std::mem::replace(&mut self.releases, within)
    }

    pub fn leave_to(&mut self, outer: EarlyReleases) {
        self.releases = outer;
    }

    pub fn lift<'v, T: EmittedValue>(
        &self,
        value: &'v T,
        names: BoundNames<'_, 'p>,
        locals: &mut LocalNames,
    ) -> LiftedValue<'v, T> {
        let Some(names) = self.releases.names(names) else {
            return LiftedValue::unlifted(value);
        };
        let declared = locals.declared().clone();
        let mut owner_names = |base: &str| locals.temporary(base);
        LentTemporaries::new(&self.rules, &mut owner_names)
            .after_declaring(declared)
            .lift(value, names)
    }
}
