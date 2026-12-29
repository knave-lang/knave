use rustc_hash::FxHashMap;

use super::closure_shape::ClosureShape;
use crate::ownership::lambda_address::LambdaAddress;
use crate::types::{TypedExpr, TypedLambda};

#[derive(Default)]
pub struct LambdaResults<'p> {
    shapes: FxHashMap<LambdaAddress, ClosureShape<'p>>,
}

impl<'p> LambdaResults<'p> {
    pub fn record(&mut self, lambda: &TypedLambda, result: ClosureShape<'p>) {
        if result.is_known() {
            self.shapes.insert(LambdaAddress::of(lambda), result);
        }
    }

    pub fn of(&self, literal: &TypedExpr) -> ClosureShape<'p> {
        (literal.lambda_value())
            .and_then(|lambda| self.shapes.get(&LambdaAddress::of(lambda)))
            .cloned()
            .unwrap_or(ClosureShape::Unknown)
    }
}
