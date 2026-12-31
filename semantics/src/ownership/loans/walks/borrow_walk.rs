use crate::core::ReferenceKind;
use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove, SlotStep};
use crate::ownership::loans::access::Borrowing;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::lent_extent::LentExtent;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::passing::WrittenBorrow;
use crate::ownership::loans::place_access::PlaceAccess;
use crate::ownership::loans::place_holdings::PlaceHoldings;
use crate::ownership::loans::place_walk::PlaceWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::scopes::temporaries::lent_temporary::LentTemporary;
use crate::ownership::loans::walked::Walked;
use crate::types::TypedExpr;

pub struct BorrowWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BorrowWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn borrowed(mut self, borrow: &WrittenBorrow<'w>, at: PointId) -> Walked {
        let inner = borrow.place();
        let read = PlaceWalk::new(self.walk).walk(inner, at);
        if let Some(temporary) = self.lent_without_its_borrows(inner) {
            return self.lend_alone(read.end, &temporary);
        }
        let held = Walked::holding(
            read.end,
            if borrow.passes_a_lent_place_on(self.walk.rules()) {
                read.held.borrowed().moved(&Self::one_reference_for_two())
            } else {
                borrow.holdings(read.held)
            },
        );
        match borrow.lending() {
            Some(lending) => self.lend_after(held, lending),
            None => self.lend_temporary(held, inner),
        }
    }

    pub fn dereferenced(self, reference: &'w TypedExpr, at: PointId) -> Walked {
        let referent = PlaceWalk::new(self.walk).referent(reference, at);
        Walked::holding(referent.end, referent.held.read())
    }

    pub fn field_read(mut self, expr: &'w TypedExpr, at: PointId) -> Walked {
        let walked = PlaceWalk::new(self.walk).walk(expr, at);
        let fields = self.walk.rules().values().fields();
        let held = if self.reborrows(expr, &walked.held) {
            walked.held.reference()
        } else {
            walked.held.read()
        };
        let read = Walked::holding(walked.end, held);
        if !expr.ty.is_reference() {
            read
        } else if fields.reads_through_a_stored_reference(expr) {
            self.read_after(read, expr)
        } else {
            self.lend_field(read, expr)
        }
    }

    fn one_reference_for_two() -> SlotLinks {
        let beneath_both = Slot::REFERENT.step(SlotStep::Referent);
        SlotLinks::from_iter([
            SlotMove::TOP_ONLY,
            SlotMove::landing(Slot::REFERENT, Slot::TOP),
            SlotMove::subtree(beneath_both, beneath_both),
        ])
    }

    fn lent_without_its_borrows(&mut self, value: &'w TypedExpr) -> Option<LentTemporary<'w>> {
        if self.walk.rules().borrow_holding_types().include(&value.ty) {
            None
        } else if self.walk.builder().scopes().notes().names(value) {
            Some(LentTemporary::named(value))
        } else {
            LentTemporary::owning(value)
        }
    }

    fn lend_field(&mut self, read: Walked, field: &'w TypedExpr) -> Walked {
        match self.lending(field) {
            Some(lending) => self.lend_after(read, lending),
            None => self.lend_temporary(read, LoanPlace::owner_at_the_root(field)),
        }
    }

    fn lending(&self, field: &TypedExpr) -> Option<Lending> {
        let extent = LentExtent::of(field, self.walk.rules().values().fields());
        let shared = <dyn LoanKind>::of(ReferenceKind::Shared);
        let lending = Lending::new(LoanPlace::of(field)?, shared, field.span);
        Some(lending.over(extent))
    }

    fn lend_temporary(&mut self, read: Walked, borrowed: &'w TypedExpr) -> Walked {
        let Some(temporary) = LentTemporary::behind(borrowed) else {
            return read;
        };
        let read = read.stepped(self.walk.builder());
        let lent = temporary.lend(self.walk.builder().scopes());
        Walked::holding(read.end, read.held.merged(lent))
    }

    fn lend_alone(&mut self, at: PointId, temporary: &LentTemporary<'w>) -> Walked {
        let point = self.walk.builder().join(&[at]);
        let lent = temporary.lend(self.walk.builder().scopes());
        Walked::holding(point, lent)
    }

    fn reborrows(&self, read: &TypedExpr, held: &PlaceHoldings) -> bool {
        read.ty.is_reference()
            && !held.root().is_empty()
            && !self.walk.rules().values().fields().copies_a_reference(read)
    }

    fn read_after(&mut self, read: Walked, field: &TypedExpr) -> Walked {
        let Some(place) = LoanPlace::of(field) else {
            return read;
        };
        let read = read.stepped(self.walk.builder());
        let borrowing = PlaceAccess::new(place, &Borrowing, field.span);
        self.walk.builder().lender(read.end).access(borrowing);
        read
    }

    fn lend_after(&mut self, read: Walked, lending: Lending) -> Walked {
        let read = read.stepped(self.walk.builder());
        let lent = self.walk.builder().lender(read.end).lend(lending);
        Walked::holding(read.end, read.held.merged(lent))
    }
}
