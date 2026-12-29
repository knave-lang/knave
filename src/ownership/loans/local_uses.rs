use super::place_access::PlaceAccess;
use super::point_facts::PointFacts;
use super::value_use::ValueUse;
use crate::core::BindingId;

pub struct LocalUses {
    local: BindingId,
}

impl LocalUses {
    pub fn of(local: BindingId) -> Self {
        Self { local }
    }

    pub fn are_at(&self, facts: &PointFacts<'_>) -> bool {
        facts.use_of(self.local).is_some() || self.accesses(facts).next().is_some()
    }

    pub fn repeat(&self, earlier: &ValueUse, facts: &PointFacts<'_>) -> bool {
        (facts.used().iter()).any(|used| used.binding == self.local && !used.is_receipt)
            || (self.accesses(facts)).any(|access| access.span() != earlier.span)
    }

    fn accesses<'p>(&self, facts: &PointFacts<'p>) -> impl Iterator<Item = &'p PlaceAccess> {
        (facts.accesses().iter()).filter(|access| access.place().root() == self.local)
    }
}
