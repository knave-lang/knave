use super::point_id::PointId;
use super::receiving_call::ReceivingCall;
use super::temporary::Temporary;
use super::temporary_scope::TemporaryScope;

#[derive(Default)]
pub struct Receipts {
    calls: Vec<ReceivingCall>,
    temporaries: Vec<Temporary>,
}

impl Receipts {
    pub fn add_call(&mut self, call: ReceivingCall) {
        self.calls.push(call);
    }

    pub fn add_temporary(&mut self, temporary: Option<Temporary>) {
        self.temporaries.extend(temporary);
    }

    pub fn end_statement(&mut self, begun: PointId, ended: PointId) {
        (self.opened_between(begun, ended)).for_each(|scope| scope.end_at(ended));
    }

    fn opened_between(
        &mut self,
        begun: PointId,
        ended: PointId,
    ) -> impl Iterator<Item = &mut TemporaryScope> {
        let calls = (self.calls.iter_mut().rev())
            .skip_while(move |call| ended < call.made_at())
            .take_while(move |call| begun < call.made_at())
            .filter_map(ReceivingCall::temporary_scope_mut);
        let temporaries = (self.temporaries.iter_mut().rev())
            .skip_while(move |temporary| ended < temporary.made)
            .take_while(move |temporary| begun < temporary.made)
            .map(|temporary| &mut temporary.scope);
        calls.chain(temporaries)
    }

    pub fn calls(&self) -> &[ReceivingCall] {
        &self.calls
    }

    pub fn temporaries(&self) -> &[Temporary] {
        &self.temporaries
    }
}
