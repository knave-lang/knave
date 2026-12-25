use super::borrowed_value::BorrowedValue;
use super::changed_holdings::ChangedHoldings;
use super::coerced_away::OutermostPossiblyCoercedAway;
use super::expression_walk::ExpressionWalk;
use super::field_reads::FieldReads;
use super::item_owner::ItemOwner;
use super::loan_place::LoanPlace;
use super::place_reading::PlaceReading;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::types::TypedExpr;

pub struct FieldWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> FieldWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn read(&mut self, field: &'w TypedExpr, at: PointId) -> Walked {
        let root = self.walk.expr(LoanPlace::owner_at_the_root(field), at);
        let mut reads = FieldReads::new(self.walk.builder().changes());
        let path = reads.path(field);
        if path.copies_its_value() {
            let held = reads.copied(field, root.held);
            return self.read_in_place(field, Walked::holding(root.end, held));
        }
        let held = reads.borrowed(field, root.held);
        let read = Walked::holding(root.end, held);
        let borrowed = if path.crosses_a_reference() {
            self.read_in_place(field, read)
        } else {
            self.lent(field, read)
        };
        if path.borrows_a_view() {
            self.possibly_coerced_away(borrowed)
        } else {
            borrowed
        }
    }

    fn possibly_coerced_away(&mut self, borrowed: Walked) -> Walked {
        let changes = self.walk.builder().changes();
        let held = ChangedHoldings::new(borrowed.held, changes).by(OutermostPossiblyCoercedAway);
        Walked::holding(borrowed.end, held)
    }

    fn read_in_place(&mut self, field: &'w TypedExpr, read: Walked) -> Walked {
        match LoanPlace::of(field).filter(|_| field.ty.is_reference()) {
            Some(place) => {
                let span = field.span;
                self.walk.read_after(read, PlaceReading { place, span })
            }
            None => read,
        }
    }

    fn lent(&mut self, field: &'w TypedExpr, read: Walked) -> Walked {
        let borrowed = BorrowedValue {
            kind: ReferenceKind::Shared,
            value: field,
        };
        match borrowed.lending() {
            Some(lending) => self.walk.lend_after(read, lending),
            None => {
                let lender = self.walk.builder().lender(read.end);
                read.beside_a_loan_of(LoanPlace::field_nearest_the_root(field), lender)
                    .borrowed_from(ItemOwner::Temporary)
            }
        }
    }
}
