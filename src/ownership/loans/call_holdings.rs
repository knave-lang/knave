use super::holdings::Holdings;
use super::passed_holdings::PassedHoldings;

pub struct CallHoldings {
    pub held: Holdings,
    pub lent: Holdings,
}

impl CallHoldings {
    pub fn of(callee: &Holdings, passed: &[PassedHoldings]) -> Self {
        let called = Self {
            held: callee.clone(),
            lent: Holdings::default(),
        };
        passed.iter().fold(called, |call, argument| {
            let argument = argument.clone().into_parts();
            Self {
                held: call.held.merged(argument.held),
                lent: call.lent.merged(argument.lent),
            }
        })
    }

    pub fn may_store_a_loan(&self) -> bool {
        self.held != Holdings::default()
    }
}
