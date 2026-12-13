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
        const BINDING: u32 = 1;

        fn kinds(kinds: &[ClosureKind]) -> FxHashMap<BindingId, ClosureKind> {
            kinds
                .iter()
                .map(|kind| (BindingId::from_index(Self::BINDING), *kind))
                .collect()
        }

        fn parameters(kinds: &[ClosureKind]) -> KnownKinds {
            KnownKinds::new(Self::kinds(kinds), Self::kinds(&[]), Self::kinds(&[]))
        }

        fn bindings(kinds: &[ClosureKind]) -> KnownKinds {
            KnownKinds::new(Self::kinds(&[]), Self::kinds(kinds), Self::kinds(&[]))
        }

        fn results(kinds: &[ClosureKind]) -> KnownKinds {
            KnownKinds::new(Self::kinds(&[]), Self::kinds(&[]), Self::kinds(kinds))
        }
    }

    #[test]
    fn an_absent_kind_agrees_with_fn() {
        let empty = KindsFixture::parameters(&[]);
        let filled = KindsFixture::parameters(&[ClosureKind::Fn]);
        assert!(empty.agrees_with(&filled));
        assert!(filled.agrees_with(&empty));
    }

    #[test]
    fn an_absent_parameter_kind_disagrees_with_fn_mut() {
        let empty = KindsFixture::parameters(&[]);
        let filled = KindsFixture::parameters(&[ClosureKind::FnMut]);
        assert!(!empty.agrees_with(&filled));
        assert!(!filled.agrees_with(&empty));
    }

    #[test]
    fn an_absent_binding_kind_disagrees_with_fn_mut() {
        let empty = KindsFixture::bindings(&[]);
        let filled = KindsFixture::bindings(&[ClosureKind::FnMut]);
        assert!(!empty.agrees_with(&filled));
    }

    #[test]
    fn an_absent_result_kind_disagrees_with_fn_once() {
        let empty = KindsFixture::results(&[]);
        let filled = KindsFixture::results(&[ClosureKind::FnOnce]);
        assert!(!empty.agrees_with(&filled));
    }
}
