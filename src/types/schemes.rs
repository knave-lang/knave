use rustc_hash::FxHashMap;

use super::ty::{Scheme, Type};
use crate::core::BindingId;

#[derive(Default)]
pub(super) struct Schemes {
    settled: FxHashMap<BindingId, Scheme>,
    pinned: FxHashMap<BindingId, Type>,
}

impl Schemes {
    pub(super) fn new(pinned: FxHashMap<BindingId, Type>) -> Self {
        Self {
            settled: FxHashMap::default(),
            pinned,
        }
    }

    pub(super) fn settle(&mut self, binding: BindingId, scheme: Scheme) {
        self.settled.insert(binding, scheme);
    }

    pub(super) fn scheme(&self, binding: BindingId) -> Option<&Scheme> {
        self.settled.get(&binding)
    }

    pub(super) fn settled(&self) -> impl Iterator<Item = (BindingId, &Scheme)> {
        (self.settled.iter()).map(|(binding, scheme)| (*binding, scheme))
    }

    pub(super) fn pin(&mut self, binding: BindingId, body: Type) {
        self.pinned.insert(binding, body);
    }

    pub(super) fn pinned(&self, binding: BindingId) -> Option<&Type> {
        self.pinned.get(&binding)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::Schemes;
    use crate::core::BindingId;
    use crate::types::ty::{Scheme, Type};

    const PINNED: BindingId = BindingId::from_index(0);
    const SETTLED: BindingId = BindingId::from_index(1);

    #[test]
    fn a_pinned_definition_has_no_scheme_until_it_settles() {
        let schemes = Schemes::new(FxHashMap::from_iter([(PINNED, Type::unit())]));
        assert_eq!(schemes.pinned(PINNED), Some(&Type::unit()));
        assert!(schemes.scheme(PINNED).is_none());
    }

    #[test]
    fn a_settled_definition_has_a_scheme_and_no_pinned_type() {
        let mut schemes = Schemes::default();
        schemes.settle(SETTLED, Scheme::monomorphic(Type::unit()));
        let bodies: Vec<(BindingId, &Type)> = (schemes.settled())
            .map(|(binding, scheme)| (binding, &scheme.body))
            .collect();
        assert_eq!(bodies, [(SETTLED, &Type::unit())]);
        assert!(schemes.scheme(SETTLED).is_some());
        assert_eq!(schemes.pinned(SETTLED), None);
    }
}
