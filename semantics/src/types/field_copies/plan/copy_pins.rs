use rustc_hash::FxHashMap;

use crate::types::schemes::MentionedGenerics;
use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub(in crate::types::field_copies) struct CopyPins {
    by_generic: FxHashMap<GenericId, SitedType>,
}

#[derive(Clone, PartialEq)]
pub(in crate::types::field_copies) enum SitedType {
    Agreed(Type),
    Differing,
}

pub(in crate::types::field_copies) struct SitePins {
    pub(in crate::types::field_copies) settled: FxHashMap<GenericId, SitedType>,
    pub(in crate::types::field_copies) waits: bool,
}

impl CopyPins {
    pub(in crate::types::field_copies) fn join(
        &mut self,
        site: FxHashMap<GenericId, SitedType>,
    ) -> bool {
        let mut changed = false;
        for (generic, passed) in site {
            changed |= match self.by_generic.get_mut(&generic) {
                Some(known) => known.loosen(passed),
                None => {
                    self.by_generic.insert(generic, passed);
                    true
                }
            };
        }
        changed
    }

    pub(in crate::types::field_copies) fn agreed(&self) -> FxHashMap<GenericId, Type> {
        let agreed = self.by_generic.iter().filter_map(|(generic, sited)| {
            let SitedType::Agreed(agreed) = sited else {
                return None;
            };
            Some((*generic, agreed.clone()))
        });
        agreed.collect()
    }

    pub(in crate::types::field_copies) fn differing(&self) -> Vec<GenericId> {
        (self.by_generic.iter())
            .filter(|(_, sited)| **sited == SitedType::Differing)
            .map(|(generic, _)| *generic)
            .collect()
    }
}

impl SitePins {
    pub(in crate::types::field_copies) fn of(
        passed: FxHashMap<GenericId, Type>,
        stays_open: impl Fn(&Type) -> bool,
        varies: impl Fn(GenericId) -> bool,
    ) -> Self {
        let sited = passed.len();
        let settled: FxHashMap<GenericId, SitedType> = (passed.into_iter())
            .filter_map(|(generic, passed)| {
                let sited = match stays_open(&passed) {
                    true => SitedType::Differing,
                    false => SitedType::of(passed, &varies)?,
                };
                Some((generic, sited))
            })
            .collect();
        Self {
            waits: settled.len() < sited,
            settled,
        }
    }
}

impl SitedType {
    pub(in crate::types::field_copies) fn of(
        passed: Type,
        varies: impl Fn(GenericId) -> bool,
    ) -> Option<Self> {
        if passed.is_concrete() {
            return Some(Self::Agreed(passed));
        }
        let mut open = MentionedGenerics::of(&passed).into_ids().into_iter();
        open.any(varies).then_some(Self::Differing)
    }

    fn loosen(&mut self, passed: Self) -> bool {
        if *self == Self::Differing || *self == passed {
            return false;
        }
        *self = Self::Differing;
        true
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashMap;

    use super::{CopyPins, SitedType};
    use crate::types::{GenericId, Type};

    struct PinsFixture {
        pins: CopyPins,
    }

    impl PinsFixture {
        fn count() -> GenericId {
            GenericId::new(0)
        }

        fn open() -> Type {
            Type::Generic(GenericId::new(1))
        }

        fn passed(types: &[Type]) -> Self {
            let mut pins = CopyPins::default();
            for passed in types {
                let sited = SitedType::of(passed.clone(), |_| true);
                pins.join(
                    sited
                        .map(|sited| (Self::count(), sited))
                        .into_iter()
                        .collect(),
                );
            }
            Self { pins }
        }
    }

    #[test]
    fn sites_that_pass_one_type_pin_it() {
        let fixture = PinsFixture::passed(&[Type::bool(), Type::bool()]);
        let expected = FxHashMap::from_iter([(PinsFixture::count(), Type::bool())]);
        assert_eq!(fixture.pins.agreed(), expected);
    }

    #[test]
    fn sites_that_pass_two_types_pin_nothing() {
        let fixture = PinsFixture::passed(&[Type::bool(), Type::shared(Type::bool())]);
        assert_eq!(fixture.pins.differing(), [PinsFixture::count()]);
    }

    #[test]
    fn a_site_that_passes_an_open_type_pins_nothing() {
        let fixture = PinsFixture::passed(&[PinsFixture::open(), Type::bool()]);
        assert_eq!(fixture.pins.differing(), [PinsFixture::count()]);
    }

    #[test]
    fn a_site_that_passes_an_unsettled_type_says_nothing() {
        assert!(SitedType::of(PinsFixture::open(), |_| false).is_none());
    }
}
