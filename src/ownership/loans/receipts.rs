use super::point_id::PointId;
use super::receiving_call::ReceivingCall;
use super::temporary::Temporary;

#[derive(Default)]
pub struct Receipts {
    calls: Vec<ReceivingCall>,
    temporaries: Vec<Temporary>,
}

impl Receipts {
    pub fn add_call(&mut self, call: ReceivingCall) {
        self.calls.push(call);
    }

    pub fn add_temporary(&mut self, temporary: Temporary) {
        if !temporary.holds_nothing() {
            self.temporaries.push(temporary);
        }
    }

    pub fn end_statement(&mut self, begun: PointId, ended: PointId) {
        (self.made_since(begun)).for_each(|temporary| temporary.end_at(ended));
    }

    pub fn end_let(&mut self, begun: PointId, ended: PointId) {
        (self.made_since(begun)).for_each(|temporary| temporary.end_with_a_let_at(ended));
    }

    fn made_since(&mut self, begun: PointId) -> impl Iterator<Item = &mut Temporary> {
        (self.temporaries.iter_mut().rev()).take_while(move |temporary| begun < temporary.made)
    }

    pub fn calls(&self) -> &[ReceivingCall] {
        &self.calls
    }

    pub fn temporaries(&self) -> &[Temporary] {
        &self.temporaries
    }
}
