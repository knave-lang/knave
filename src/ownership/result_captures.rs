use super::lambda_marks::LambdaMarks;
use super::loans::CaptureUses;
use super::returning::Returning;
use crate::core::BindingId;
use crate::types::{ReturnedValues, TypedExpr, TypedLambda, TypedProgram};

pub struct ResultCaptures {
    captures: LambdaMarks<Vec<BindingId>>,
}

impl ResultCaptures {
    pub fn mark(program: &mut TypedProgram) {
        Self::of(program)
            .captures
            .write(program, |facts, captures| {
                facts.result_captures.clone_from(captures);
            });
    }

    fn of(program: &TypedProgram) -> Self {
        let values = ReturnedValues::new(program);
        let mut result = Self {
            captures: LambdaMarks::default(),
        };
        for returning in Returning::all_in(program) {
            let closures = values.closures(returning.lambda());
            result.record(returning.lambda(), &closures);
        }
        result
    }

    fn record(&mut self, returning: &TypedLambda, closures: &[&TypedExpr]) {
        let captures: Vec<BindingId> = closures
            .iter()
            .filter_map(|value| value.lambda_value())
            .flat_map(CaptureUses::in_body_of)
            .map(|captured| captured.place.root())
            .collect();
        if !captures.is_empty() {
            self.captures.insert(returning, captures);
        }
    }
}
