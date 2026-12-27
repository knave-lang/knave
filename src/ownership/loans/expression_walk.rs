use super::argument_rules::ArgumentRules;
use super::body_builder::BodyBuilder;
use super::borrowed_value::BorrowedValue;
use super::called_holdings::CalledHoldings;
use super::holdings::Holdings;
use super::item_reads::ItemReads;
use super::lending::Lending;
use super::loan_rules::LoanRules;
use super::place_reading::PlaceReading;
use super::point_id::PointId;
use super::walked::Walked;
use crate::types::{TypedBlock, TypedExpr, TypedExprKind, TypedStructExpr};

pub trait ExpressionWalk<'w> {
    fn expr(&mut self, expr: &'w TypedExpr, at: PointId) -> Walked;

    fn block(&mut self, block: &'w TypedBlock, at: PointId) -> Walked;

    fn rules(&self) -> &'w LoanRules<'w>;

    fn argument_rules(&self) -> &'w dyn ArgumentRules;

    fn builder(&mut self) -> &mut BodyBuilder<'w>;

    fn item_reads(&self, callback: &'w TypedExpr) -> ItemReads;

    fn called(&mut self, call: CalledHoldings<'_, 'w>) -> Holdings;

    fn place_root(&mut self, place: &'w TypedExpr, at: PointId) -> Walked {
        match &place.kind {
            TypedExprKind::Struct(TypedStructExpr::Field(owner, _)) => self.place_root(owner, at),
            _ => self.expr(place, at),
        }
    }

    fn sequence(&mut self, values: Vec<&'w TypedExpr>, at: PointId) -> Walked {
        values.into_iter().fold(Walked::at(at), |walked, value| {
            let next = self.expr(value, walked.end);
            Walked::holding(next.end, walked.held.merged(next.held))
        })
    }

    fn joined(&mut self, branches: Vec<Walked>) -> Walked {
        let (ends, held): (Vec<PointId>, Vec<Holdings>) = branches
            .into_iter()
            .map(|branch| (branch.end, branch.held))
            .unzip();
        let joined = self.builder().join(&ends);
        Walked::holding(
            joined,
            held.into_iter().fold(Holdings::default(), Holdings::merged),
        )
    }

    fn lend_borrowed(&mut self, borrowed: BorrowedValue<'w>, read: Walked) -> Walked {
        match borrowed.lending() {
            Some(lending) => self.lend_after(read, lending),
            None => {
                let lender = self.builder().lender(read.end);
                read.beside_a_loan_of(borrowed.temporary(), lender)
            }
        }
    }

    fn lend_after(&mut self, read: Walked, lending: Lending) -> Walked {
        let point = self.builder().join(&[read.end]);
        let lent = self.builder().lender(point).lend(lending);
        Walked::holding(point, read.held.merged(lent))
    }

    fn read_after(&mut self, read: Walked, reading: PlaceReading) -> Walked {
        let point = self.builder().join(&[read.end]);
        self.builder()
            .lender(point)
            .read(reading.place, reading.span);
        Walked::holding(point, read.held)
    }
}
