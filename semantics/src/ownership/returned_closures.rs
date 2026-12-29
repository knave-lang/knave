use super::lambda_nesting::LambdaNesting;
use super::returning::Returning;
use crate::types::{ReturnedValues, TypedExpr, TypedProgram};

pub struct ClosuresReturnedBy<'p> {
    pub returning: Returning<'p>,
    pub closures: Vec<&'p TypedExpr>,
}

pub struct ReturnedClosures<'p> {
    nesting: LambdaNesting<'p>,
    each: Vec<ClosuresReturnedBy<'p>>,
}

impl<'p> ReturnedClosures<'p> {
    pub fn in_program(program: &'p TypedProgram) -> Self {
        let nesting = LambdaNesting::of(program);
        let values = ReturnedValues::new(program);
        let each = nesting
            .lambdas()
            .map(|returning| ClosuresReturnedBy {
                closures: values.closures(returning.lambda()),
                returning,
            })
            .filter(|returned| !returned.closures.is_empty())
            .collect();
        Self { nesting, each }
    }

    pub fn nesting(&self) -> &LambdaNesting<'p> {
        &self.nesting
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClosuresReturnedBy<'p>> {
        self.each.iter()
    }
}
