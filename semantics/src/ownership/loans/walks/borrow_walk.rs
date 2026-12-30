use crate::core::ReferenceKind;
use crate::ownership::loan_slots::{Slot, SlotLinks, SlotMove, SlotStep};
use crate::ownership::loans::access::Borrowing;
use crate::ownership::loans::expression_walk::ExpressionWalk;
use crate::ownership::loans::lending::Lending;
use crate::ownership::loans::lent_extent::LentExtent;
use crate::ownership::loans::loan_kind::LoanKind;
use crate::ownership::loans::loan_place::LoanPlace;
use crate::ownership::loans::place_access::PlaceAccess;
use crate::ownership::loans::place_holdings::PlaceHoldings;
use crate::ownership::loans::place_walk::PlaceWalk;
use crate::ownership::loans::point_id::PointId;
use crate::ownership::loans::scopes::lent_temporary::LentTemporary;
use crate::ownership::loans::walked::Walked;
use crate::types::{Type, TypedExpr};

pub struct BorrowWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BorrowWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn borrowed(
        mut self,
        (kind, borrow): (ReferenceKind, &Type),
        inner: &'w TypedExpr,
        at: PointId,
    ) -> Walked {
        let read = PlaceWalk::new(self.walk).walk(inner, at);
        if let Some(temporary) = self.lent_without_its_borrows(inner) {
            return self.lend_alone(read.end, &temporary);
        }
        let held = Walked::holding(
            read.end,
            if inner.ty == *borrow {
                read.held.reference()
            } else if self.walk.rules().ties().gives_a_lent_place(inner) {
                read.held.borrowed().moved(&Self::one_reference_for_two())
            } else {
                read.held.borrowed()
            },
        );
        match self.lending(kind, inner) {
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
        match self.lending(ReferenceKind::Shared, field) {
            Some(lending) => self.lend_after(read, lending),
            None => self.lend_temporary(read, LoanPlace::owner_at_the_root(field)),
        }
    }

    fn lending(&self, kind: ReferenceKind, lent: &TypedExpr) -> Option<Lending> {
        let extent = LentExtent::of(lent, self.walk.rules().values().fields());
        let lending = Lending::new(LoanPlace::of(lent)?, <dyn LoanKind>::of(kind), lent.span);
        Some(lending.over(extent))
    }

    fn lend_temporary(&mut self, read: Walked, borrowed: &'w TypedExpr) -> Walked {
        let Some(temporary) = LentTemporary::behind(borrowed) else {
            return read;
        };
        let lent = self.lend_alone(read.end, &temporary);
        Walked::holding(lent.end, read.held.merged(lent.held))
    }

    fn lend_alone(&mut self, at: PointId, temporary: &LentTemporary<'w>) -> Walked {
        let point = self.walk.builder().join(&[at]);
        let lent = temporary.lend(self.walk.builder(), point);
        Walked::holding(point, lent)
    }

    fn reborrows(&self, read: &TypedExpr, held: &PlaceHoldings) -> bool {
        read.ty.is_reference()
            && !held.is_empty()
            && !self.walk.rules().values().fields().copies_a_reference(read)
    }

    fn read_after(&mut self, read: Walked, field: &TypedExpr) -> Walked {
        let Some(place) = LoanPlace::of(field) else {
            return read;
        };
        let point = self.walk.builder().join(&[read.end]);
        self.walk
            .builder()
            .lender(point)
            .access(PlaceAccess::new(place, &Borrowing, field.span));
        Walked::holding(point, read.held)
    }

    fn lend_after(&mut self, read: Walked, lending: Lending) -> Walked {
        let point = self.walk.builder().join(&[read.end]);
        let lent = self.walk.builder().lender(point).lend(lending);
        Walked::holding(point, read.held.merged(lent))
    }
}
