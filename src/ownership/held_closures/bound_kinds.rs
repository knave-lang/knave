use rustc_hash::FxHashMap;

use super::given_kinds::GivenKinds;
use super::kind_map::KindMap;
use crate::core::BindingId;
use crate::types::Copying;

#[derive(Clone, Default)]
pub(in crate::ownership) struct BoundKinds {
    named: KindMap,
    taken: KindMap,
    captures: FxHashMap<BindingId, Copying>,
}

impl BoundKinds {
    pub(in crate::ownership) fn insert(&mut self, binding: BindingId, kinds: GivenKinds) {
        self.named.insert(binding, kinds.named());
        self.taken.insert(binding, kinds.taken());
        match kinds.captures() {
            Copying::Copies => self.captures.remove(&binding),
            captures => self.captures.insert(binding, captures),
        };
    }

    pub(in crate::ownership) fn get(&self, binding: BindingId) -> Option<GivenKinds> {
        let captures = self.captures.get(&binding).copied().unwrap_or_default();
        let kinds = GivenKinds::new(self.named.get(binding)?, self.taken.get(binding)?);
        Some(kinds.taking(captures))
    }

    pub(in crate::ownership) fn agree_with(&self, other: &Self) -> bool {
        self.named.agrees_with(&other.named)
            && self.taken.agrees_with(&other.taken)
            && self.captures == other.captures
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::{BindingArena, BindingInfo, BindingKind};
    use crate::types::ClosureKind;

    struct BoundKindsFixture {
        closure: BindingId,
        kinds: BoundKinds,
    }

    impl BoundKindsFixture {
        fn new() -> Self {
            let closure = BindingInfo::new("closure".into(), BindingKind::Local, None);
            Self {
                closure: BindingArena::default().add(closure),
                kinds: BoundKinds::default(),
            }
        }

        fn bind(&mut self, captures: Copying) {
            let kinds = GivenKinds::always(ClosureKind::Fn).taking(captures);
            self.kinds.insert(self.closure, kinds);
        }

        fn captures(&self) -> Option<Copying> {
            self.kinds.get(self.closure).map(GivenKinds::captures)
        }
    }

    #[test]
    fn a_binding_keeps_only_the_captures_of_its_last_closure() {
        let mut fixture = BoundKindsFixture::new();
        fixture.bind(Copying::Moves);
        fixture.bind(Copying::Copies);
        assert_eq!(fixture.captures(), Some(Copying::Copies));
    }
}
