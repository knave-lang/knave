use super::holdings::Holdings;
use super::point_id::PointId;
use super::receipts::Receipts;
use super::receiving_call::ReceivingCall;
use super::temporary::Temporary;
use crate::types::TypedExpr;

pub struct ReceiptWriter<'r> {
    receipts: &'r mut Receipts,
    point: PointId,
}

impl<'r> ReceiptWriter<'r> {
    pub fn new(receipts: &'r mut Receipts, point: PointId) -> Self {
        Self { receipts, point }
    }

    pub fn add_temporary(&mut self, value: &TypedExpr, held: &Holdings) {
        let temporary = Temporary::holding(held, &value.ty, self.point);
        self.receipts.add_temporary(temporary);
    }

    pub fn add_call(&mut self, call: ReceivingCall) {
        self.receipts.add_call(call);
    }

    pub fn end_statement(&mut self, begun: PointId) {
        self.receipts.end_statement(begun, self.point);
    }
}
