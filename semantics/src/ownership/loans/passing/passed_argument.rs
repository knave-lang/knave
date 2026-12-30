use crate::core::ReferenceKind;
use crate::ownership::loans::access::Copying;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::lender::Lender;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_access::PlaceAccess;
use crate::ownership::loans::place_holdings::PlaceHoldings;
use crate::source::Span;
use crate::types::{Type, TypedArgument};

pub struct PassedArgument<'a> {
    argument: &'a TypedArgument,
    held: PlaceHoldings,
}

impl<'a> PassedArgument<'a> {
    pub fn new(argument: &'a TypedArgument, layers_taken_off: usize, held: PlaceHoldings) -> Self {
        Self {
            argument,
            held: Self::behind(&argument.value.ty, layers_taken_off, held),
        }
    }

    pub fn held(self) -> PlaceHoldings {
        self.held
    }

    fn place(&self) -> Option<LoanPlace> {
        LoanPlace::of(&self.argument.value)
    }

    fn span(&self) -> Span {
        self.argument.value.span
    }

    pub fn lent(
        self,
        kind: &'static dyn LoanKind,
        lender: &mut Lender<'_>,
    ) -> (PlaceHoldings, Holdings) {
        let lent = self
            .place()
            .map(|place| Lending::new(place, kind, self.span()).over(self.argument.borrow.into()))
            .map(|lending| lender.lend(lending))
            .unwrap_or_default();
        (self.held, lent)
    }

    pub fn copy(&self, lender: &mut Lender<'_>) {
        if let Some(place) = self.place() {
            lender.access(PlaceAccess::new(place, &Copying, self.span()));
        }
    }

    pub fn move_out(&self, lender: &mut Lender<'_>) {
        if let Some(place) = self.place() {
            lender.move_out(place, self.span());
        }
    }

    fn behind(passed: &Type, layers: usize, held: PlaceHoldings) -> PlaceHoldings {
        if layers == 0 {
            return held;
        }
        let reference = PlaceHoldings::from(held.reference());
        let (landed, reached) = (0..layers).fold((passed, reference), |(ty, held), _| match ty {
            Type::Ref(_, referent) => (&**referent, held.referent(ReferenceKind::Shared)),
            Type::Mut(_, referent) => (&**referent, held.referent(ReferenceKind::Mutable)),
            _ => (ty, held),
        });
        match landed {
            Type::Mut(..) => reached.reference().into(),
            _ => reached.read().into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PassedArgument;
    use crate::ownership::loan_slots::SlotMove;
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::types::Type;

    struct LayeredHoldings;

    impl LayeredHoldings {
        const OUTER: LoanId = LoanId::Lent(0);
        const INNER: LoanId = LoanId::Lent(1);
        const INNERMOST: LoanId = LoanId::Lent(2);

        fn loans_behind(layers: usize, passed: &Type) -> Vec<LoanId> {
            let held = [Self::INNER, Self::OUTER].into_iter().fold(
                Holdings::from(Self::INNERMOST),
                |referent, reference| {
                    (referent.moved(&SlotMove::INTO_A_REFERENCE.into()))
                        .merged(Holdings::from(reference))
                },
            );
            let behind = PassedArgument::behind(passed, layers, held.into()).read();
            behind.known().loans().map(|(_, loan)| loan).collect()
        }
    }

    #[test]
    fn a_layer_taken_off_leaves_the_loans_of_the_outer_shared_reference() {
        let twice = Type::shared(Type::shared(Type::unit()));
        assert_eq!(
            LayeredHoldings::loans_behind(1, &twice),
            [LayeredHoldings::INNER, LayeredHoldings::INNERMOST]
        );
    }

    #[test]
    fn a_layer_taken_off_a_mut_borrow_keeps_the_loans_of_the_outer_reference() {
        let changing = Type::shared(Type::mutable(Type::unit()));
        assert_eq!(
            LayeredHoldings::loans_behind(1, &changing),
            [
                LayeredHoldings::OUTER,
                LayeredHoldings::INNER,
                LayeredHoldings::INNERMOST
            ]
        );
    }

    #[test]
    fn only_a_mut_borrow_on_the_way_keeps_its_loans_beside_the_reached_one() {
        let reached = Type::mutable(Type::unit());
        let behind_shared = Type::shared(Type::shared(reached.clone()));
        let behind_changing = Type::mutable(Type::mutable(reached));
        assert_eq!(
            LayeredHoldings::loans_behind(2, &behind_shared),
            [LayeredHoldings::INNER, LayeredHoldings::INNERMOST]
        );
        assert_eq!(
            LayeredHoldings::loans_behind(2, &behind_changing),
            [
                LayeredHoldings::OUTER,
                LayeredHoldings::INNER,
                LayeredHoldings::INNERMOST
            ]
        );
    }
}
