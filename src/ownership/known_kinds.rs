use super::kind_map::KindMap;
use super::kind_maps::KindMaps;

pub struct KnownKinds {
    parameters: KindMap,
    bindings: KindMap,
    results: KindMap,
}

impl KnownKinds {
    pub fn of(maps: KindMaps<'_>) -> Self {
        Self {
            parameters: maps.parameters.clone(),
            bindings: maps.bindings.clone(),
            results: maps.results.clone(),
        }
    }

    pub fn agrees_with_known(&self, known: &KnownKinds) -> bool {
        self.agrees_with(known.maps())
    }

    fn maps(&self) -> KindMaps<'_> {
        KindMaps {
            parameters: &self.parameters,
            bindings: &self.bindings,
            results: &self.results,
        }
    }

    pub fn agrees_with(&self, maps: KindMaps<'_>) -> bool {
        self.parameters.agrees_with(maps.parameters)
            && self.bindings.agrees_with(maps.bindings)
            && self.results.agrees_with(maps.results)
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::*;
    use crate::core::BindingId;
    use crate::types::ClosureKind;

    struct KindsFixture {
        empty: KindMap,
        filled: KindMap,
    }

    impl KindsFixture {
        const BINDING: u32 = 1;

        fn new(kind: ClosureKind) -> Self {
            Self {
                empty: Self::map(None),
                filled: Self::map(Some(kind)),
            }
        }

        fn map(kind: Option<ClosureKind>) -> KindMap {
            let kinds: FxHashMap<BindingId, ClosureKind> = kind
                .map(|kind| (BindingId::from_index(Self::BINDING), kind))
                .into_iter()
                .collect();
            KindMap::from(kinds)
        }

        fn parameters(&self, parameters: &KindMap) -> bool {
            self.agrees(KindMaps {
                parameters,
                bindings: &self.empty,
                results: &self.empty,
            })
        }

        fn bindings(&self, bindings: &KindMap) -> bool {
            self.agrees(KindMaps {
                parameters: &self.empty,
                bindings,
                results: &self.empty,
            })
        }

        fn results(&self, results: &KindMap) -> bool {
            self.agrees(KindMaps {
                parameters: &self.empty,
                bindings: &self.empty,
                results,
            })
        }

        fn agrees(&self, maps: KindMaps<'_>) -> bool {
            let empty = KindMaps {
                parameters: &self.empty,
                bindings: &self.empty,
                results: &self.empty,
            };
            KnownKinds::of(empty).agrees_with(maps)
        }
    }

    #[test]
    fn an_absent_kind_agrees_with_fn() {
        let fixture = KindsFixture::new(ClosureKind::Fn);
        assert!(fixture.parameters(&fixture.filled));
    }

    #[test]
    fn an_absent_parameter_kind_disagrees_with_fn_mut() {
        let fixture = KindsFixture::new(ClosureKind::FnMut);
        assert!(!fixture.parameters(&fixture.filled));
    }

    #[test]
    fn an_absent_binding_kind_disagrees_with_fn_mut() {
        let fixture = KindsFixture::new(ClosureKind::FnMut);
        assert!(!fixture.bindings(&fixture.filled));
    }

    #[test]
    fn an_absent_result_kind_disagrees_with_fn_once() {
        let fixture = KindsFixture::new(ClosureKind::FnOnce);
        assert!(!fixture.results(&fixture.filled));
    }
}
