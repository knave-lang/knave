use crate::types::{PassedCall, TypedExpr};

pub struct ReturnedCallback<'p> {
    closure: &'p TypedExpr,
    positions_by_parameter: Vec<Vec<usize>>,
}

impl<'p> ReturnedCallback<'p> {
    pub fn new(closure: &'p TypedExpr, positions_by_parameter: Vec<Vec<usize>>) -> Self {
        Self {
            closure,
            positions_by_parameter,
        }
    }

    pub fn callee_of(call: PassedCall<'p>) -> Self {
        let positions = 0..call.arguments.len();
        Self::new(
            call.callee,
            positions.map(|position| vec![position]).collect(),
        )
    }

    pub fn closure(&self) -> &'p TypedExpr {
        self.closure
    }

    pub fn slots_by_parameter(&self, first_slot: usize) -> Vec<Vec<usize>> {
        (self.positions_by_parameter.iter())
            .map(|positions| {
                positions
                    .iter()
                    .map(|position| first_slot + position)
                    .collect()
            })
            .collect()
    }
}
