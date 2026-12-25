use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::CarriedType;
use crate::types::owners::MentionedLocals;
use crate::types::{TypedExpr, TypedLambda};

#[derive(Clone, Default, PartialEq, Eq)]
pub struct HeldLocals {
    by_local: FxHashMap<BindingId, CarriedType>,
    lent: Option<BindingId>,
}

impl HeldLocals {
    pub fn with(mut self, starts: impl IntoIterator<Item = (BindingId, CarriedType)>) -> Self {
        (starts.into_iter()).for_each(|(local, carried)| self.add(local, carried));
        self
    }

    pub fn known_in(&self, lambda: &TypedLambda) -> Self {
        let parameters = lambda.params.iter().map(|parameter| parameter.binding);
        let mentioned = (lambda.body.expressions())
            .flat_map(MentionedLocals::of)
            .map(|(local, _)| local);
        let locals = parameters.chain(mentioned).collect::<FxHashSet<_>>();
        let lent = self.lent.filter(|place| locals.contains(place));
        let known = locals.into_iter().map(|local| (local, self.of(local)));
        Self {
            lent,
            ..Self::default()
        }
        .with(known)
    }

    pub fn lending(place: BindingId) -> Self {
        Self {
            lent: Some(place),
            ..Self::default()
        }
    }

    pub fn lend(&self, place: &TypedExpr) -> bool {
        self.lent.is_some() && place.place_root() == self.lent
    }

    pub fn are_in(&self, local: BindingId) -> bool {
        self.lent == Some(local) || !self.of(local).is_free()
    }

    pub fn add(&mut self, local: BindingId, carried: CarriedType) {
        if !carried.is_free() {
            let known = self.of(local);
            self.by_local.insert(local, known.merged(carried));
        }
    }

    pub fn of(&self, local: BindingId) -> CarriedType {
        let carried = self.by_local.get(&local);
        carried.cloned().unwrap_or(CarriedType::Free)
    }
}
