use super::carried_type::{CarriedParts, CarriedType};
use crate::types::owners::IteratorDrop;

pub struct CarriedIterators<'c> {
    carried: &'c CarriedType,
}

impl<'c> CarriedIterators<'c> {
    pub fn of(carried: &'c CarriedType) -> Self {
        Self { carried }
    }

    pub fn drop(&self) -> IteratorDrop {
        match self.carried {
            CarriedType::Free | CarriedType::Reference(_) => IteratorDrop::Plain,
            CarriedType::Whole => IteratorDrop::Unknown,
            CarriedType::Named(parts) => {
                let arguments = (parts.arguments.iter()).map(|part| Self::of(part).drop());
                IteratorDrop::of_each(arguments.chain([parts.iterators]))
            }
        }
    }

    pub fn with_a_plain_outermost(&self) -> CarriedType {
        match self.carried {
            CarriedType::Named(parts) => CarriedType::Named(CarriedParts {
                iterators: IteratorDrop::Plain,
                ..parts.clone()
            }),
            other => other.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::CarriedIterators;
    use crate::core::BindingId;
    use crate::ownership::carried::carried_type::{CarriedParts, CarriedType};
    use crate::types::owners::IteratorDrop;

    struct IteratorFixture;

    impl IteratorFixture {
        fn unknown_iterator_of(item: CarriedType) -> CarriedType {
            CarriedType::Named(CarriedParts {
                binding: BindingId::from_index(1),
                lifetimes: FxHashSet::default(),
                arguments: vec![item],
                iterators: IteratorDrop::Unknown,
            })
        }

        fn marked(carried: &CarriedType) -> IteratorDrop {
            let marked = CarriedIterators::of(carried).with_a_plain_outermost();
            CarriedIterators::of(&marked).drop()
        }
    }

    #[test]
    fn a_plain_iterator_leaves_the_iterators_among_its_items_unknown() {
        let inner = IteratorFixture::unknown_iterator_of(CarriedType::Free.borrowed());
        assert_eq!(IteratorFixture::marked(&inner), IteratorDrop::Plain);
        let outer = IteratorFixture::unknown_iterator_of(inner);
        assert_eq!(IteratorFixture::marked(&outer), IteratorDrop::Unknown);
    }

    #[test]
    fn only_a_carried_value_without_a_known_type_has_unknown_iterators() {
        let drop = |carried: &CarriedType| CarriedIterators::of(carried).drop();
        assert_eq!(drop(&CarriedType::Free), IteratorDrop::Plain);
        assert_eq!(drop(&CarriedType::Whole), IteratorDrop::Unknown);
        assert_eq!(drop(&CarriedType::Whole.borrowed()), IteratorDrop::Plain);
        assert_eq!(
            IteratorFixture::marked(&CarriedType::Whole),
            IteratorDrop::Unknown
        );
    }
}
