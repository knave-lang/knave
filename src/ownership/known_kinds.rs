use super::held_types::HeldTypes;
use super::kind_map::KindMap;
use super::kind_maps::KindMaps;
use super::parameter_kinds::ParameterKinds;

pub(super) struct KnownKinds {
    parameters: ParameterKinds,
    bindings: KindMap,
    held: HeldTypes,
    results: HeldTypes,
}

impl KnownKinds {
    pub(super) fn of(maps: KindMaps<'_>) -> Self {
        Self {
            parameters: maps.parameters.clone(),
            bindings: maps.bindings.clone(),
            held: maps.held.clone(),
            results: maps.results.clone(),
        }
    }

    pub(super) fn agrees_with(&self, maps: KindMaps<'_>) -> bool {
        self.parameters.agree_with(maps.parameters)
            && self.bindings.agrees_with(maps.bindings)
            && self.held == *maps.held
            && self.results == *maps.results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::BindingId;
    use crate::types::{ClosureKind, Type};

    #[derive(Default)]
    struct KindsFixture {
        parameters: ParameterKinds,
        bindings: KindMap,
        held: HeldTypes,
        results: HeldTypes,
    }

    impl KindsFixture {
        const BINDING: BindingId = BindingId::from_index(1);

        fn kinds(kind: ClosureKind) -> KindMap {
            let mut kinds = KindMap::default();
            kinds.insert(Self::BINDING, kind);
            kinds
        }

        fn types(kind: ClosureKind) -> HeldTypes {
            let mut types = HeldTypes::default();
            let function = Type::Function(kind, Vec::new(), Box::new(Type::unit()));
            types.record(Self::BINDING, function);
            types
        }

        fn agrees_with_nothing_known(&self) -> bool {
            KnownKinds::of(Self::default().maps()).agrees_with(self.maps())
        }

        fn maps(&self) -> KindMaps<'_> {
            KindMaps {
                parameters: &self.parameters,
                bindings: &self.bindings,
                held: &self.held,
                results: &self.results,
            }
        }
    }

    #[test]
    fn an_absent_kind_agrees_with_fn() {
        let fixture = KindsFixture {
            parameters: ParameterKinds {
                kinds: KindsFixture::kinds(ClosureKind::Fn),
                ..ParameterKinds::default()
            },
            bindings: KindsFixture::kinds(ClosureKind::Fn),
            held: KindsFixture::types(ClosureKind::Fn),
            results: KindsFixture::types(ClosureKind::Fn),
        };
        assert!(fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_parameter_kind_disagrees_with_fn_mut() {
        let fixture = KindsFixture {
            parameters: ParameterKinds {
                kinds: KindsFixture::kinds(ClosureKind::FnMut),
                ..ParameterKinds::default()
            },
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_limit_disagrees_with_fn() {
        let fixture = KindsFixture {
            parameters: ParameterKinds {
                kept_limits: KindsFixture::kinds(ClosureKind::Fn),
                ..ParameterKinds::default()
            },
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_binding_kind_disagrees_with_fn_mut() {
        let fixture = KindsFixture {
            bindings: KindsFixture::kinds(ClosureKind::FnMut),
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_held_type_disagrees_with_fn_mut() {
        let fixture = KindsFixture {
            held: KindsFixture::types(ClosureKind::FnMut),
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_result_type_disagrees_with_fn_once() {
        let fixture = KindsFixture {
            results: KindsFixture::types(ClosureKind::FnOnce),
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }
}
