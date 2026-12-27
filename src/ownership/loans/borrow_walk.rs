use super::access::Borrowing;
use super::expression_walk::ExpressionWalk;
use super::lending::Lending;
use super::loan_kind::LoanKind;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::place_path::PlacePath;
use super::point_id::PointId;
use super::walked::Walked;
use crate::core::ReferenceKind;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct BorrowWalk<'c, 'w> {
    walk: &'c mut dyn ExpressionWalk<'w>,
}

impl<'c, 'w> BorrowWalk<'c, 'w> {
    pub fn new(walk: &'c mut dyn ExpressionWalk<'w>) -> Self {
        Self { walk }
    }

    pub fn borrowed(mut self, kind: ReferenceKind, inner: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.walk.place_root(inner, at);
        let held = (self.walk.rules().stored_references()).held_by_a_borrow_of(inner, read.held);
        match LoanPlace::of(inner) {
            Some(place) => {
                let lending = Lending::new(place, <dyn LoanKind>::of(kind), inner.span);
                self.lend(Walked::holding(read.end, held), lending)
            }
            None => Walked::holding(read.end, held),
        }
    }

    pub fn dereferenced(self, reference: &'w TypedExpr, at: PointId) -> Walked {
        let read = self.walk.read_without_moving(reference, at);
        Walked::holding(read.end, read.held.referent())
    }

    pub fn field_read(mut self, expr: &'w TypedExpr, owner: &'w TypedExpr, at: PointId) -> Walked {
        let root = self
            .walk
            .walk_without_access(PlacePath::start_of(owner), at);
        let stored = self.walk.rules().stored_references();
        let read = Walked::holding(root.end, stored.held_by(expr, root.held));
        match LoanPlace::of(expr).filter(|_| expr.ty.is_reference()) {
            Some(place) if stored.are_read_through(expr) => self.read_after(read, place, expr.span),
            Some(place) => {
                let shared = <dyn LoanKind>::of(ReferenceKind::Shared);
                let within = Walked::holding(read.end, read.held.within());
                self.lend(within, Lending::new(place, shared, expr.span))
            }
            None => read,
        }
    }

    fn read_after(&mut self, read: Walked, place: LoanPlace, span: Span) -> Walked {
        let point = self.walk.builder().join(&[read.end]);
        self.walk
            .builder()
            .lender(point)
            .access(PlaceAccess::new(place, &Borrowing, span));
        Walked::holding(point, read.held)
    }

    fn lend(&mut self, read: Walked, lending: Lending) -> Walked {
        let point = self.walk.builder().join(&[read.end]);
        let lent = self.walk.builder().lender(point).lend(lending);
        Walked::holding(point, read.held.merged(lent))
    }
}
