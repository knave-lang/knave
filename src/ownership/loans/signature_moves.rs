use super::borrow_holding_types::BorrowHoldingTypes;
use super::part_moves::PartMoves;
use super::part_placement::PartPlacement;
use super::type_parts::TypeParts;
use super::value_part::ValuePart;
use crate::core::BindingId;
use crate::types::{GenericId, Lifetime, Type};

pub struct SignatureMoves<'t> {
    from: &'t Type,
    to: &'t Type,
    holding: &'t BorrowHoldingTypes<'t>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BorrowSource {
    Variable(GenericId),
    Written(BindingId),
    Shared,
    Opaque,
}

#[derive(Clone, Copy)]
struct SourcePart {
    source: BorrowSource,
    part: ValuePart,
}

#[derive(Clone, Copy)]
struct SourceMove {
    taken: SourcePart,
    put: SourcePart,
}

impl<'t> SignatureMoves<'t> {
    pub fn new(from: &'t Type, to: &'t Type, holding: &'t BorrowHoldingTypes<'t>) -> Self {
        Self { from, to, holding }
    }

    pub fn placed(&self) -> PartMoves {
        let put = self.sources(&TypeParts::of(self.to));
        let found: Vec<SourceMove> = (self.sources(&TypeParts::of(self.from)).into_iter())
            .flat_map(|taken| put.iter().map(move |put| SourceMove { taken, put: *put }))
            .filter(SourceMove::may_carry_a_borrow)
            .collect();
        (found.iter())
            .filter(|moved| !found.iter().any(|inner| moved.is_covered_by(inner)))
            .map(SourceMove::placement)
            .collect::<Vec<_>>()
            .into()
    }

    fn sources(&self, parts: &TypeParts<'_>) -> Vec<SourcePart> {
        (self.source_of(parts.ty()).into_iter())
            .map(|source| SourcePart {
                source,
                part: parts.part(),
            })
            .chain((parts.inner().iter()).flat_map(|inner| self.sources(inner)))
            .collect()
    }

    fn source_of(&self, ty: &Type) -> Option<BorrowSource> {
        match ty {
            Type::Generic(generic) => Some(BorrowSource::Variable(*generic)),
            Type::Ref(Lifetime::Written(lifetime), _)
            | Type::Mut(Lifetime::Written(lifetime), _) => Some(BorrowSource::Written(*lifetime)),
            Type::Ref(..) | Type::Mut(..) => Some(BorrowSource::Shared),
            Type::Function(..) | Type::TraitObject(_) => Some(BorrowSource::Opaque),
            _ if self.holding.is_iterator(ty) => Some(BorrowSource::Opaque),
            Type::Named(name, _) => {
                (self.holding.is_defined_with_a_borrow(*name)).then_some(BorrowSource::Shared)
            }
            Type::Primitive(_) | Type::Var(_) => None,
        }
    }
}

impl SourceMove {
    fn may_carry_a_borrow(&self) -> bool {
        self.taken.source == self.put.source
            || self.taken.source == BorrowSource::Opaque
            || self.put.source == BorrowSource::Opaque
    }

    fn is_covered_by(&self, inner: &Self) -> bool {
        self.crosses_a_reference()
            && matches!(inner.taken.source, BorrowSource::Variable(_))
            && inner.taken.part.behind(self.taken.part).is_some()
            && inner.put.part.behind(self.put.part).is_some()
    }

    fn crosses_a_reference(&self) -> bool {
        self.taken.source == self.put.source
            && matches!(
                self.taken.source,
                BorrowSource::Shared | BorrowSource::Written(_)
            )
    }

    fn placement(&self) -> PartPlacement {
        if self.taken.source == self.put.source && self.is_of_a_variable() {
            PartPlacement::moving(self.taken.part, self.put.part)
        } else {
            PartPlacement::spread(self.taken.part, self.put.part)
        }
    }

    fn is_of_a_variable(&self) -> bool {
        matches!(self.taken.source, BorrowSource::Variable(_))
    }
}

#[cfg(test)]
mod tests {
    use super::{PartMoves, PartPlacement, SignatureMoves, ValuePart};
    use crate::core::{BindingId, ClosureKind, PrimitiveType};
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loans::borrow_holding_types::BorrowHoldingTypes;
    use crate::types::{GenericId, Lifetime, Type};

    struct SignatureFixture {
        source: LambdaSource,
    }

    impl SignatureFixture {
        const LEFT: usize = 0;
        const RIGHT: usize = 1;

        fn new() -> Self {
            Self {
                source: LambdaSource::new(
                    "(defn main ()\n  (local halves (pair 1 2))\n  (println (first halves)))",
                ),
            }
        }

        fn pair(&self, left: Type, right: Type) -> Type {
            match &self.source.binder("halves").ty {
                Type::Named(pair, _) => Type::Named(*pair, vec![left, right]),
                _ => unreachable!("the fixture binds a pair"),
            }
        }

        fn variable(position: usize) -> Type {
            Type::Generic(GenericId::new(position))
        }

        fn number() -> Type {
            Type::Primitive(PrimitiveType::I64)
        }

        fn lent_for(lifetime: u32) -> Type {
            let written = Lifetime::Written(BindingId::from_index(lifetime));
            Type::Ref(written, Box::new(Self::number()))
        }

        fn closure() -> Type {
            Type::Function(ClosureKind::Fn, Vec::new(), Box::new(Self::number()))
        }

        fn placed(&self, from: &Type, to: &Type) -> PartMoves {
            let holding = BorrowHoldingTypes::new(self.source.program());
            SignatureMoves::new(from, to, &holding).placed()
        }

        fn half(position: usize) -> ValuePart {
            ValuePart::WHOLE.at(position)
        }
    }

    #[test]
    fn a_variable_moves_only_to_the_parts_that_name_it() {
        let fixture = SignatureFixture::new();
        let (left, right) = (SignatureFixture::variable(0), SignatureFixture::variable(1));
        let swapped = fixture.pair(right, left.clone());
        let to_the_right = PartPlacement::moving(
            ValuePart::WHOLE,
            SignatureFixture::half(SignatureFixture::RIGHT),
        );
        assert_eq!(fixture.placed(&left, &swapped), to_the_right.into());
    }

    #[test]
    fn a_shared_lifetime_moves_to_each_part_that_borrows() {
        let fixture = SignatureFixture::new();
        let lent = Type::shared(SignatureFixture::number());
        let moves = fixture.placed(&lent, &fixture.pair(lent.clone(), lent.clone()));
        let spread = [SignatureFixture::LEFT, SignatureFixture::RIGHT]
            .map(|half| PartPlacement::spread(ValuePart::WHOLE, SignatureFixture::half(half)));
        assert_eq!(moves, spread.to_vec().into());
    }

    #[test]
    fn a_written_lifetime_moves_only_to_the_parts_that_write_it() {
        let fixture = SignatureFixture::new();
        let (first, second) = (SignatureFixture::lent_for(1), SignatureFixture::lent_for(2));
        let moves = fixture.placed(&second, &fixture.pair(first, second.clone()));
        let to_the_right = PartPlacement::spread(
            ValuePart::WHOLE,
            SignatureFixture::half(SignatureFixture::RIGHT),
        );
        assert_eq!(moves, to_the_right.into());
    }

    #[test]
    fn a_closure_may_hold_any_argument() {
        let fixture = SignatureFixture::new();
        let returned = fixture.pair(SignatureFixture::variable(0), SignatureFixture::closure());
        let into_the_closure = PartPlacement::spread(
            ValuePart::WHOLE,
            SignatureFixture::half(SignatureFixture::RIGHT),
        );
        let moves = fixture.placed(&SignatureFixture::variable(1), &returned);
        assert_eq!(moves, into_the_closure.into());
    }

    #[test]
    fn a_reference_to_variables_keeps_them_apart() {
        let fixture = SignatureFixture::new();
        let halves = fixture.pair(SignatureFixture::variable(0), SignatureFixture::variable(1));
        let lent = Type::shared(halves);
        let apart = [SignatureFixture::LEFT, SignatureFixture::RIGHT]
            .map(SignatureFixture::half)
            .map(|half| PartPlacement::moving(half, half));
        assert_eq!(fixture.placed(&lent, &lent), apart.to_vec().into());
    }

    #[test]
    fn a_number_carries_no_borrow() {
        let fixture = SignatureFixture::new();
        let number = SignatureFixture::number();
        assert!(fixture.placed(&number, &number).lose_everything());
    }

    #[test]
    fn a_reference_beside_a_variable_keeps_its_own_borrow() {
        let fixture = SignatureFixture::new();
        let variable = SignatureFixture::variable(0);
        let beside = fixture.pair(Type::shared(SignatureFixture::number()), variable.clone());
        let moves = fixture.placed(&beside, &Type::shared(variable));
        let [left, right] =
            [SignatureFixture::LEFT, SignatureFixture::RIGHT].map(SignatureFixture::half);
        let each = vec![
            PartPlacement::spread(left, ValuePart::WHOLE),
            PartPlacement::moving(right, ValuePart::WHOLE),
        ];
        assert_eq!(moves, each.into());
    }

    #[test]
    fn a_reference_reaches_a_part_that_no_variable_reaches() {
        let fixture = SignatureFixture::new();
        let variable = SignatureFixture::variable(0);
        let returned = fixture.pair(variable.clone(), Type::shared(SignatureFixture::number()));
        let moves = fixture.placed(&Type::shared(variable), &returned);
        let [left, right] =
            [SignatureFixture::LEFT, SignatureFixture::RIGHT].map(SignatureFixture::half);
        let each = vec![
            PartPlacement::spread(ValuePart::WHOLE, right),
            PartPlacement::moving(ValuePart::WHOLE, left),
        ];
        assert_eq!(moves, each.into());
    }

    #[test]
    fn a_closure_may_give_what_it_holds_to_any_part() {
        let fixture = SignatureFixture::new();
        let moves = fixture.placed(&SignatureFixture::closure(), &SignatureFixture::variable(0));
        assert_eq!(moves, PartMoves::spread());
    }
}
