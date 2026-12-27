use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::Lifetime;
use crate::types::owners::IteratorDrop;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CarriedType {
    Free,
    Whole,
    Reference(Box<CarriedType>),
    Named(CarriedParts),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CarriedParts {
    pub binding: BindingId,
    pub lifetimes: FxHashSet<Lifetime>,
    pub arguments: Vec<CarriedType>,
    pub iterators: IteratorDrop,
}

impl CarriedType {
    pub fn is_free(&self) -> bool {
        *self == Self::Free
    }

    pub fn borrowed(self) -> Self {
        Self::Reference(Box::new(self))
    }

    pub fn dereferenced(self) -> Self {
        match self {
            Self::Reference(place) => *place,
            other => other,
        }
    }

    pub fn behind_references(self) -> Self {
        match self {
            Self::Reference(place) => place.behind_references(),
            other => other,
        }
    }

    pub fn parts_of(&self, binding: BindingId) -> Option<&CarriedParts> {
        match self {
            Self::Named(parts) if parts.binding == binding => Some(parts),
            _ => None,
        }
    }

    pub fn sole_argument(&self) -> &Self {
        match self {
            Self::Named(CarriedParts {
                lifetimes,
                arguments,
                ..
            }) if lifetimes.is_empty()
                && let [argument] = arguments.as_slice() =>
            {
                argument
            }
            _ => &Self::Whole,
        }
    }

    pub fn merged(self, other: Self) -> Self {
        if self.is_free() || self == other {
            other
        } else if other.is_free() {
            self
        } else {
            Self::Whole
        }
    }
}

impl CarriedParts {
    pub fn carried(self) -> CarriedType {
        if self.lifetimes.is_empty() && self.arguments.iter().all(CarriedType::is_free) {
            CarriedType::Free
        } else {
            CarriedType::Named(self)
        }
    }
}

#[cfg(test)]
mod tests {
    use rustc_hash::FxHashSet;

    use super::{CarriedParts, CarriedType};
    use crate::core::BindingId;
    use crate::types::Lifetime;
    use crate::types::owners::IteratorDrop;

    struct PartsFixture;

    impl PartsFixture {
        fn parts(arguments: Vec<CarriedType>) -> CarriedParts {
            CarriedParts {
                binding: BindingId::from_index(1),
                lifetimes: FxHashSet::default(),
                arguments,
                iterators: IteratorDrop::Plain,
            }
        }
    }

    #[test]
    fn parts_that_carry_nothing_are_free() {
        let free = PartsFixture::parts(vec![CarriedType::Free]);
        assert!(free.carried().is_free());
        let hidden = CarriedParts {
            lifetimes: FxHashSet::from_iter([Lifetime::Elided]),
            ..PartsFixture::parts(vec![CarriedType::Free])
        };
        assert!(!hidden.carried().is_free());
        let part = PartsFixture::parts(vec![CarriedType::Free, CarriedType::Whole]);
        assert!(!part.carried().is_free());
    }

    #[test]
    fn two_shapes_merge_into_the_whole_value() {
        let (free, borrow) = (CarriedType::Free, CarriedType::Free.borrowed());
        assert_eq!(free.clone().merged(borrow.clone()), borrow);
        assert_eq!(borrow.clone().merged(free), borrow);
        assert_eq!(borrow.clone().merged(borrow.clone()), borrow);
        let nested = borrow.clone().borrowed();
        assert_eq!(borrow.merged(nested), CarriedType::Whole);
    }

    #[test]
    fn only_a_reference_has_a_place_of_its_own() {
        let nested = CarriedType::Free.borrowed().borrowed();
        assert_eq!(nested.clone().dereferenced(), CarriedType::Free.borrowed());
        assert_eq!(nested.behind_references(), CarriedType::Free);
        assert_eq!(CarriedType::Whole.dereferenced(), CarriedType::Whole);
        assert_eq!(CarriedType::Whole.behind_references(), CarriedType::Whole);
    }

    #[test]
    fn only_a_type_of_one_argument_has_a_sole_argument() {
        let borrow = CarriedType::Free.borrowed();
        let one = CarriedType::Named(PartsFixture::parts(vec![borrow.clone()]));
        assert_eq!(*one.sole_argument(), borrow);
        let hidden = CarriedType::Named(CarriedParts {
            lifetimes: FxHashSet::from_iter([Lifetime::Elided]),
            ..PartsFixture::parts(vec![borrow.clone()])
        });
        let two = CarriedType::Named(PartsFixture::parts(vec![borrow.clone(), borrow.clone()]));
        for other in [hidden, two, borrow] {
            assert_eq!(*other.sole_argument(), CarriedType::Whole);
        }
    }

    #[test]
    fn parts_belong_to_their_own_type() {
        let carried = CarriedType::Named(PartsFixture::parts(vec![CarriedType::Whole]));
        assert!(carried.parts_of(BindingId::from_index(1)).is_some());
        assert!(carried.parts_of(BindingId::from_index(2)).is_none());
        assert!(
            CarriedType::Whole
                .parts_of(BindingId::from_index(1))
                .is_none()
        );
    }
}
