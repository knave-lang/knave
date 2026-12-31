use crate::core::ReferenceKind;
use crate::ownership::loan_slots::FieldReads;
use crate::ownership::loans::holdings::Holdings;
use crate::ownership::loans::lender::Lender;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::lent_extent::LentExtent;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::loan_rules::LoanRules;
use crate::ownership::loans::place_holdings::PlaceHoldings;
use crate::types::{ChangedRoot, Type, TypedExpr};

pub struct WrittenBorrow<'w> {
    kind: ReferenceKind,
    ty: &'w Type,
    place: &'w TypedExpr,
    extent: LentExtent,
}

impl<'w> WrittenBorrow<'w> {
    pub fn new(
        (kind, ty): (ReferenceKind, &'w Type),
        place: &'w TypedExpr,
        fields: &FieldReads<'_>,
    ) -> Self {
        Self {
            kind,
            ty,
            place,
            extent: LentExtent::of(place, fields),
        }
    }

    pub fn of_a_place(value: &'w TypedExpr, fields: &FieldReads<'_>) -> Option<Self> {
        ChangedRoot::written_loan(value)
            .filter(|place| LoanPlace::of(place).is_some())
            .map(|place| Self::new((ReferenceKind::Mutable, &value.ty), place, fields))
    }

    pub fn place(&self) -> &'w TypedExpr {
        self.place
    }

    pub fn lent(&self, held: PlaceHoldings, lender: &mut Lender<'_>) -> Holdings {
        let lent = (self.lending()).map_or_else(Holdings::default, |lending| lender.lend(lending));
        self.holdings(held).merged(lent)
    }

    pub fn holdings(&self, held: PlaceHoldings) -> Holdings {
        if self.place.ty == *self.ty {
            held.reference()
        } else {
            held.borrowed()
        }
    }

    pub fn passes_a_lent_place_on(&self, rules: &LoanRules<'_>) -> bool {
        self.place.ty != *self.ty && rules.ties().gives_a_lent_place(self.place)
    }

    pub fn lending(&self) -> Option<Lending> {
        LoanPlace::of(self.place)
            .map(|place| Lending::new(place, <dyn LoanKind>::of(self.kind), self.place.span))
            .map(|lending| lending.over(self.extent))
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenBorrow;
    use crate::core::ReferenceKind;
    use crate::ownership::lambda_source::LambdaSource;
    use crate::ownership::loan_slots::{FieldReads, Slot};
    use crate::ownership::loans::holdings::Holdings;
    use crate::ownership::loans::loan_id::LoanId;
    use crate::types::Type;

    struct BorrowedLocal;

    impl BorrowedLocal {
        const PROGRAM: &str =
            "(defn main ()\n  (local v (vec 1))\n  (local place v)\n  (println (len place)))";
        const LOAN: LoanId = LoanId::Lent(0);

        fn slots_of_the_held_loan(borrow: impl Fn(&Type) -> Type) -> Vec<Slot> {
            let source = LambdaSource::new(Self::PROGRAM);
            let place = source.bound("place");
            let ty = borrow(&place.ty);
            let fields = FieldReads::new(source.program());
            let written = WrittenBorrow::new((ReferenceKind::Shared, &ty), place, &fields);
            let held = written.holdings(Holdings::from(Self::LOAN).into());
            held.loans().map(|(slot, _)| slot).collect()
        }

        fn slots_of_the_loan() -> Vec<Slot> {
            let held = Holdings::from(Self::LOAN);
            held.loans().map(|(slot, _)| slot).collect()
        }
    }

    #[test]
    fn a_reborrow_keeps_the_loans_of_its_place_where_they_are() {
        let held = BorrowedLocal::slots_of_the_held_loan(Type::clone);
        assert_eq!(held, BorrowedLocal::slots_of_the_loan());
    }

    #[test]
    fn a_new_reference_holds_the_loans_of_its_place_beneath_it() {
        let held = BorrowedLocal::slots_of_the_held_loan(|ty| Type::shared(ty.clone()));
        assert_ne!(held, BorrowedLocal::slots_of_the_loan());
    }
}
