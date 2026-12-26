use super::lent_lifetimes::LentLifetimes;
use crate::core::BindingId;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum LoanShape {
    Free,
    Reference(ReferenceLoan, Box<LoanShape>),
    Contained(Vec<LoanShape>),
    Declared(DeclaredShape),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ReferenceLoan {
    Lent,
    Free,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DeclaredShape {
    pub owner: BindingId,
    pub lent: LentLifetimes,
    pub arguments: Vec<LoanShape>,
}

impl LoanShape {
    pub fn reference(loan: ReferenceLoan, referent: Self) -> Self {
        if loan == ReferenceLoan::Free && referent.is_free() {
            Self::Free
        } else {
            Self::Reference(loan, Box::new(referent))
        }
    }

    pub fn contained(parts: Vec<Self>) -> Self {
        if parts.iter().all(Self::is_free) {
            Self::Free
        } else {
            Self::Contained(parts)
        }
    }

    pub fn declared(shape: DeclaredShape) -> Self {
        if shape.lent == LentLifetimes::None && shape.arguments.iter().all(Self::is_free) {
            Self::Free
        } else {
            Self::Declared(shape)
        }
    }

    pub fn is_free(&self) -> bool {
        matches!(self, Self::Free)
    }

    pub fn shifted(self, offset: isize) -> Option<Self> {
        let step = if offset < 0 {
            Self::referent
        } else {
            |shape| Some(Self::reference(ReferenceLoan::Free, shape))
        };
        (0..offset.unsigned_abs()).try_fold(self, |shape, _| step(shape))
    }

    fn referent(self) -> Option<Self> {
        match self {
            Self::Free => Some(Self::Free),
            Self::Reference(_, referent) => Some(*referent),
            Self::Contained(parts) => Self::referents(parts).map(Self::contained),
            Self::Declared(shape) if shape.lent == LentLifetimes::None => {
                Self::referents(shape.arguments).map(Self::contained)
            }
            Self::Declared(_) => None,
        }
    }

    fn referents(parts: Vec<Self>) -> Option<Vec<Self>> {
        parts.into_iter().map(Self::referent).collect()
    }

    pub fn nesting(&self) -> usize {
        1 + match self {
            Self::Free => 0,
            Self::Reference(_, referent) => referent.nesting(),
            Self::Contained(parts) => Self::deepest_nesting(parts),
            Self::Declared(shape) => Self::deepest_nesting(&shape.arguments),
        }
    }

    fn deepest_nesting(parts: &[Self]) -> usize {
        parts.iter().map(Self::nesting).max().unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::{DeclaredShape, LoanShape, ReferenceLoan};
    use crate::core::BindingId;
    use crate::ownership::loans::lent_lifetimes::LentLifetimes;

    struct ShapeFixture;

    impl ShapeFixture {
        fn lent() -> LoanShape {
            LoanShape::reference(ReferenceLoan::Lent, LoanShape::Free)
        }

        fn declared(lent: LentLifetimes) -> LoanShape {
            LoanShape::declared(DeclaredShape {
                owner: BindingId::from_index(1),
                lent,
                arguments: vec![LoanShape::reference(ReferenceLoan::Free, Self::lent())],
            })
        }
    }

    #[test]
    fn a_free_shape_has_a_free_referent() {
        assert_eq!(LoanShape::Free.shifted(-1), Some(LoanShape::Free));
    }

    #[test]
    fn the_referent_of_a_container_reads_through_each_part() {
        let behind = LoanShape::reference(ReferenceLoan::Free, ShapeFixture::lent());
        let parts = LoanShape::contained(vec![behind, LoanShape::Free]);
        assert_eq!(
            parts.shifted(-1),
            Some(LoanShape::contained(vec![
                ShapeFixture::lent(),
                LoanShape::Free
            ]))
        );
    }

    #[test]
    fn a_declared_type_has_a_referent_only_when_it_lends_no_lifetime_of_its_own() {
        assert_eq!(
            ShapeFixture::declared(LentLifetimes::None).shifted(-1),
            Some(LoanShape::contained(vec![ShapeFixture::lent()]))
        );
        assert_eq!(
            ShapeFixture::declared(LentLifetimes::Every).shifted(-1),
            None
        );
    }
}
