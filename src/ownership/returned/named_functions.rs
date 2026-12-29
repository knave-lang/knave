use super::returned_calls::ReturnedCalls;
use super::returned_values::ReturnedValues;
use crate::types::{Type, TypedExpr};

pub struct NamedFunctions<'w, 'p> {
    calls: &'w ReturnedCalls<'p>,
    values: &'w ReturnedValues<'p>,
}

impl<'w, 'p> NamedFunctions<'w, 'p> {
    pub fn new(calls: &'w ReturnedCalls<'p>, values: &'w ReturnedValues<'p>) -> Self {
        Self { calls, values }
    }

    pub fn slots_returned_by(
        &self,
        function: &'p TypedExpr,
        slots_by_parameter: Vec<Vec<usize>>,
    ) -> Vec<usize> {
        (self.parameters_returned_by(function).into_iter())
            .zip(slots_by_parameter)
            .filter(|(is_returned, _)| *is_returned)
            .flat_map(|(_, slots)| slots)
            .collect()
    }

    fn parameters_returned_by(&self, function: &'p TypedExpr) -> Vec<bool> {
        match &function.ty {
            Type::Function(_, parameters, result) if self.values.holds_a_borrow(result) => {
                let flow = self.calls.flow_through(function);
                (parameters.iter().enumerate())
                    .map(|(position, parameter)| {
                        flow.parts_at(position).include_its_contents()
                            && self.gives_back_one_borrow(parameter)
                    })
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn gives_back_one_borrow(&self, parameter: &Type) -> bool {
        self.values.holds_one_borrow_path(parameter) && !self.values.holds_an_iterator(parameter)
    }
}
