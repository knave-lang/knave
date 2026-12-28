use super::bound_kinds::BoundKinds;
use super::held_types::HeldTypes;
use super::kind_maps::KindMaps;
use super::parameter_kinds::ParameterKinds;

#[derive(Default)]
pub(in crate::ownership) struct KnownKinds {
    parameters: ParameterKinds,
    bindings: BoundKinds,
    held: HeldTypes,
    results: HeldTypes,
}

impl KnownKinds {
    pub(in crate::ownership) fn of(maps: KindMaps<'_>) -> Self {
        Self {
            parameters: maps.parameters.clone(),
            bindings: maps.bindings.clone(),
            held: maps.held.clone(),
            results: maps.results.clone(),
        }
    }

    pub(in crate::ownership) fn held(&self) -> &HeldTypes {
        &self.held
    }

    pub(in crate::ownership) fn agrees_with(&self, maps: KindMaps<'_>) -> bool {
        self.parameters.agree_with(maps.parameters)
            && self.bindings.agree_with(maps.bindings)
            && self.held == *maps.held
            && self.results == *maps.results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::BindingId;
    use crate::ownership::held_closures::KindMap;
    use crate::ownership::held_closures::given_kinds::GivenKinds;
    use crate::types::{ClosureKind, Type};

    #[derive(Default)]
    struct KindsFixture {
        parameters: ParameterKinds,
        bindings: BoundKinds,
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

        fn parameters(kind: ClosureKind) -> ParameterKinds {
            let mut parameters = ParameterKinds::default();
            parameters.replace_kinds(Self::kinds(kind));
            parameters
        }

        fn kept_parameters(limit: ClosureKind) -> ParameterKinds {
            let mut parameters = ParameterKinds::default();
            parameters.replace_kept_limits(Self::kinds(limit));
            parameters
        }

        fn bound(kinds: GivenKinds) -> BoundKinds {
            let mut bound = BoundKinds::default();
            bound.insert(Self::BINDING, kinds);
            bound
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
            parameters: KindsFixture::parameters(ClosureKind::Fn),
            bindings: KindsFixture::bound(GivenKinds::CALLABLE_AGAIN),
            held: KindsFixture::types(ClosureKind::Fn),
            results: KindsFixture::types(ClosureKind::Fn),
        };
        assert!(fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_parameter_kind_disagrees_with_fn_mut() {
        let fixture = KindsFixture {
            parameters: KindsFixture::parameters(ClosureKind::FnMut),
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_limit_disagrees_with_fn() {
        let fixture = KindsFixture {
            parameters: KindsFixture::kept_parameters(ClosureKind::Fn),
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_binding_kind_disagrees_with_fn_mut() {
        let fixture = KindsFixture {
            bindings: KindsFixture::bound(GivenKinds::new(ClosureKind::FnMut, ClosureKind::Fn)),
            ..KindsFixture::default()
        };
        assert!(!fixture.agrees_with_nothing_known());
    }

    #[test]
    fn an_absent_kind_of_a_taken_binding_disagrees_with_fn_mut() {
        let fixture = KindsFixture {
            bindings: KindsFixture::bound(GivenKinds::new(ClosureKind::Fn, ClosureKind::FnMut)),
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
