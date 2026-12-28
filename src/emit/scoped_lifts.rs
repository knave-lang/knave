use super::emitted_value::EmittedValue;
use super::lent_temporaries::LentTemporaries;
use super::lifted_value::LiftedValue;
use super::locals::LocalNames;
use super::owner_rules::OwnerRules;
use super::released_temporaries::BoundNames;

pub struct ScopedLifts<'r, 'p, 'n> {
    rules: &'r OwnerRules<'p>,
    locals: &'n mut LocalNames,
}

impl<'r, 'p, 'n> ScopedLifts<'r, 'p, 'n> {
    pub fn new(rules: &'r OwnerRules<'p>, locals: &'n mut LocalNames) -> Self {
        Self { rules, locals }
    }

    pub fn lift<'v, T: EmittedValue>(
        self,
        value: &'v T,
        names: BoundNames<'r, 'p>,
    ) -> LiftedValue<'v, T> {
        let declared = self.locals.declared().clone();
        let mut owner_names = |base: &str| self.locals.temporary(base);
        LentTemporaries::new(self.rules, &mut owner_names)
            .after_declaring(declared)
            .lift(value, names)
    }
}
