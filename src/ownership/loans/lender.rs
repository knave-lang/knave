use super::access::Move;
use super::body_records::BodyRecords;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::receiving_call::ReceivingCall;
use super::temporary::Temporary;
use crate::source::Span;
use crate::types::TypedExpr;

pub struct Lender<'l> {
    records: BodyRecords<'l>,
    point: PointId,
}

impl<'l> Lender<'l> {
    pub fn new(records: BodyRecords<'l>, point: PointId) -> Self {
        Self { records, point }
    }

    pub fn lend(&mut self, lending: Lending) -> Holdings {
        let access = lending.access();
        let loan = self.records.loans.record(lending, self.point);
        self.access(access.lending(loan));
        Holdings::from(loan)
    }

    pub fn move_out(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Move, span));
    }

    pub fn lend_temporary(&mut self, value: &TypedExpr, held: &Holdings) {
        let temporary = Temporary::holding(held, &value.ty, self.point);
        self.records.receipts.add_temporary(temporary);
    }

    pub fn add_call(&mut self, call: ReceivingCall) {
        self.records.receipts.add_call(call);
    }

    pub fn access(&mut self, access: PlaceAccess) {
        self.records.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.records
            .graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.values() {
            self.records.graph.using(point, value.binding(), span);
        }
    }
}
