use super::access::{Borrowing, Move};
use super::body_records::BodyRecords;
use super::holdings::Holdings;
use super::lending::Lending;
use super::loan_place::LoanPlace;
use super::place_access::PlaceAccess;
use super::point_id::PointId;
use super::receipt_writer::ReceiptWriter;
use super::value_use::ValueUse;
use crate::ownership::loan_slots::Slot;
use crate::source::Span;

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

    pub fn record(&mut self, (slot, lending): (Slot, Lending)) -> Holdings {
        Holdings::from((
            slot,
            self.records.loans.record_captured(lending, self.point),
        ))
    }

    pub fn read(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Borrowing, span));
    }

    pub fn move_out(&mut self, place: LoanPlace, span: Span) {
        self.access(PlaceAccess::new(place, &Move, span));
    }

    pub fn receipts(&mut self) -> ReceiptWriter<'_> {
        ReceiptWriter::new(self.records.receipts, self.point)
    }

    fn access(&mut self, access: PlaceAccess) {
        self.records.graph.access(self.point, access);
    }

    pub fn receive(&mut self, passed: &Holdings, span: Span) {
        let point = self.point;
        self.records
            .graph
            .receive(point, passed.loans().map(|(_, loan)| loan));
        for value in passed.known().values() {
            let used = ValueUse::receipt(value.binding(), span);
            self.records.graph.using(point, used);
        }
    }
}
