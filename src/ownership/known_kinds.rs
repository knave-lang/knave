use rustc_hash::FxHashMap;

use crate::core::BindingId;
use crate::types::ClosureKind;

pub struct KnownKinds {
    parameters: FxHashMap<BindingId, ClosureKind>,
    bindings: FxHashMap<BindingId, ClosureKind>,
    results: FxHashMap<BindingId, ClosureKind>,
}

impl KnownKinds {
    pub fn new(
        parameters: FxHashMap<BindingId, ClosureKind>,
        bindings: FxHashMap<BindingId, ClosureKind>,
        results: FxHashMap<BindingId, ClosureKind>,
    ) -> Self {
        Self {
            parameters,
            bindings,
            results,
        }
    }

    pub fn agrees_with(&self, other: &KnownKinds) -> bool {
        Self::same_kinds(&self.parameters, &other.parameters)
            && Self::same_kinds(&self.bindings, &other.bindings)
            && Self::same_kinds(&self.results, &other.results)
    }

    fn same_kinds(
        known: &FxHashMap<BindingId, ClosureKind>,
        found: &FxHashMap<BindingId, ClosureKind>,
    ) -> bool {
        known
            .keys()
            .chain(found.keys())
            .all(|binding| Self::kind(known, binding) == Self::kind(found, binding))
    }

    fn kind(kinds: &FxHashMap<BindingId, ClosureKind>, binding: &BindingId) -> ClosureKind {
        kinds.get(binding).copied().unwrap_or(ClosureKind::Fn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct KindsFixture;

    impl KindsFixture {
        fn known(parameters: &[(u32, ClosureKind)]) -> KnownKinds {
            KnownKinds::new(
                parameters
                    .iter()
                    .map(|(binding, kind)| (BindingId::from_index(*binding), *kind))
                    .collect(),
                FxHashMap::default(),
                FxHashMap::default(),
            )
        }
    }

    #[test]
    fn an_absent_kind_agrees_with_fn() {
        let empty = KindsFixture::known(&[]);
        let filled = KindsFixture::known(&[(1, ClosureKind::Fn)]);
        assert!(empty.agrees_with(&filled));
        assert!(filled.agrees_with(&empty));
    }

    #[test]
    fn an_absent_kind_disagrees_with_fn_mut() {
        let empty = KindsFixture::known(&[]);
        let filled = KindsFixture::known(&[(1, ClosureKind::FnMut)]);
        assert!(!empty.agrees_with(&filled));
        assert!(!filled.agrees_with(&empty));
    }
}
