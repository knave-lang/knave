use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::type_parts::TypeParts;
use super::value_part::ValuePart;
use crate::types::Type;

pub struct TypeMoves<'t> {
    from: &'t Type,
    to: &'t Type,
}

type Unmatched = fn(&TypeParts<'_>) -> Option<PartPlacement>;

impl<'t> TypeMoves<'t> {
    pub fn new(from: &'t Type, to: &'t Type) -> Self {
        Self { from, to }
    }

    pub fn into_a_known_part(&self) -> PartMoves {
        let moves = self.into_a_possible_part();
        if moves.lose_everything() {
            PartMoves::spread()
        } else {
            moves
        }
    }

    pub fn into_a_possible_part(&self) -> PartMoves {
        self.found(|lost| {
            (!lost.is_a_variable()).then(|| PartPlacement::spread(lost.part(), ValuePart::WHOLE))
        })
    }

    pub fn into_a_shared_part(&self) -> PartMoves {
        self.found(|_| None)
    }

    fn found(&self, unmatched: Unmatched) -> PartMoves {
        Self::found_among(
            &TypeParts::of(self.from),
            &TypeParts::of(self.to),
            unmatched,
        )
    }

    fn found_among(from: &TypeParts<'_>, to: &TypeParts<'_>, unmatched: Unmatched) -> PartMoves {
        let found = to.placements_of(from);
        if !found.is_empty() {
            return PartMoves::from(found);
        }
        let inner = from.inner();
        if inner.is_empty() {
            return PartMoves::from(Vec::from_iter(unmatched(from)));
        }
        (inner.iter())
            .map(|part| Self::found_among(part, to, unmatched))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{PartMoves, PartPlacement, TypeMoves, ValuePart};
    use crate::core::{BindingId, PrimitiveType};
    use crate::types::{GenericId, Type};

    struct TypesFixture {
        left: Type,
        right: Type,
        pair: Type,
    }

    impl TypesFixture {
        const LEFT: usize = 0;
        const PAIR: u32 = 0;

        fn new() -> Self {
            let left = Type::Generic(GenericId::new(0));
            let right = Type::Generic(GenericId::new(1));
            let pair = BindingId::from_index(Self::PAIR);
            Self {
                pair: Type::Named(pair, vec![left.clone(), right.clone()]),
                left,
                right,
            }
        }

        fn left_half() -> ValuePart {
            ValuePart::WHOLE.at(Self::LEFT)
        }
    }

    #[test]
    fn a_half_moves_to_its_place_in_the_pair() {
        let types = TypesFixture::new();
        let placed = PartPlacement::moving(ValuePart::WHOLE, TypesFixture::left_half());
        let moves = TypeMoves::new(&types.left, &types.pair).into_a_possible_part();
        assert_eq!(moves, PartMoves::from(placed));
    }

    #[test]
    fn a_pair_gives_only_the_half_that_the_result_names() {
        let types = TypesFixture::new();
        let taken = PartPlacement::moving(TypesFixture::left_half(), ValuePart::WHOLE);
        let moves = TypeMoves::new(&types.pair, &types.left).into_a_possible_part();
        assert_eq!(moves, PartMoves::from(taken));
    }

    #[test]
    fn a_variable_that_the_result_does_not_name_is_lost() {
        let types = TypesFixture::new();
        let moves = TypeMoves::new(&types.left, &types.right);
        assert!(moves.into_a_possible_part().lose_everything());
        assert_eq!(moves.into_a_known_part(), PartMoves::spread());
    }

    #[test]
    fn a_known_type_that_the_result_does_not_name_may_be_anywhere_in_it() {
        let types = TypesFixture::new();
        let number = Type::Primitive(PrimitiveType::I64);
        let moves = TypeMoves::new(&number, &types.pair);
        assert_eq!(moves.into_a_possible_part(), PartMoves::spread());
        assert!(moves.into_a_shared_part().lose_everything());
    }
}
