mod held_borrow;
mod held_reads;
mod held_value;

pub use held_borrow::HeldBorrow;
pub use held_reads::HeldReads;
pub use held_value::HeldValue;

use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::owners::MentionedLocals;
use crate::types::{TypedExpr, TypedLambda};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct HeldLocals {
    by_local: FxHashMap<BindingId, HeldValue>,
    lent: Option<BindingId>,
}

impl HeldLocals {
    pub fn lending(place: BindingId) -> Self {
        Self {
            lent: Some(place),
            ..Self::default()
        }
    }

    pub fn known_in(&self, lambda: &TypedLambda) -> Self {
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        let mentioned = (lambda.body.expressions())
            .flat_map(MentionedLocals::of)
            .map(|(local, _)| local);
        let locals = parameters.chain(mentioned).collect::<FxHashSet<_>>();
        Self {
            lent: self.lent.filter(|place| locals.contains(place)),
            by_local: (locals.into_iter())
                .filter_map(|local| Some((local, self.by_local.get(&local)?.clone())))
                .collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.by_local.is_empty() && self.lent.is_none()
    }

    pub fn lend(&self, place: &TypedExpr) -> bool {
        self.lent.is_some() && place.place_root() == self.lent
    }

    pub fn are_mentioned_in(&self, code: &TypedExpr) -> bool {
        (MentionedLocals::of(code).into_iter())
            .any(|(local, mention)| self.are_read_at(local, mention))
    }

    fn are_read_at(&self, local: BindingId, mention: &TypedExpr) -> bool {
        self.lent == Some(local) || !self.read_at(local, mention).is_free()
    }

    pub fn read_at(&self, local: BindingId, mention: &TypedExpr) -> CarriedType {
        (self.by_local.get(&local))
            .filter(|held| held.reads.include(mention))
            .map_or(CarriedType::Free, |held| held.carried.clone())
    }

    pub fn of(&self, local: BindingId) -> CarriedType {
        (self.by_local.get(&local)).map_or(CarriedType::Free, |held| held.carried.clone())
    }

    fn add(&mut self, local: BindingId, held: HeldValue) {
        if held.carried.is_free() {
            return;
        }
        let held = match self.by_local.get(&local) {
            Some(known) => known.joined(held),
            None => held,
        };
        self.by_local.insert(local, held);
    }
}

impl Extend<(BindingId, HeldValue)> for HeldLocals {
    fn extend<T: IntoIterator<Item = (BindingId, HeldValue)>>(&mut self, values: T) {
        (values.into_iter()).for_each(|(local, held)| self.add(local, held));
    }
}

impl FromIterator<(BindingId, HeldValue)> for HeldLocals {
    fn from_iter<T: IntoIterator<Item = (BindingId, HeldValue)>>(values: T) -> Self {
        let mut held = Self::default();
        held.extend(values);
        held
    }
}

impl IntoIterator for HeldLocals {
    type Item = (BindingId, HeldValue);
    type IntoIter = std::collections::hash_map::IntoIter<BindingId, HeldValue>;

    fn into_iter(self) -> Self::IntoIter {
        self.by_local.into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::{HeldLocals, HeldValue};
    use crate::core::BindingId;
    use crate::ownership::CarriedType;

    #[test]
    fn a_name_that_carries_nothing_holds_nothing() {
        let local = BindingId::from_index(0);
        let held = HeldLocals::from_iter([(local, HeldValue::everywhere(CarriedType::Free))]);
        assert!(held.is_empty());
    }

    #[test]
    fn a_name_holds_what_each_of_its_values_carries() {
        let local = BindingId::from_index(0);
        let reference = CarriedType::Reference(Box::new(CarriedType::Free));
        let values = [CarriedType::Whole, reference].map(HeldValue::everywhere);
        let held = HeldLocals::from_iter(values.map(|value| (local, value)));
        assert!(held.of(local) == CarriedType::Whole);
    }
}
