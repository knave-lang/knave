use super::lambda_nesting::LambdaNesting;
use super::returning::Returning;
use crate::types::{ReturnedValues, TypedExpr, TypedProgram};

pub struct ClosuresReturnedBy<'p> {
    pub returning: Returning<'p>,
    pub closures: Vec<&'p TypedExpr>,
}

pub struct ReturnedClosures<'p> {
    each: Vec<ClosuresReturnedBy<'p>>,
}

impl<'p> ReturnedClosures<'p> {
    pub fn of(nesting: &LambdaNesting<'p>, program: &'p TypedProgram) -> Self {
        let values = ReturnedValues::new(program);
        let each = nesting
            .lambdas()
            .map(|returning| ClosuresReturnedBy {
                closures: values.closures(returning.lambda()),
                returning,
            })
            .filter(|returned| !returned.closures.is_empty())
            .collect();
        Self { each }
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClosuresReturnedBy<'p>> {
        self.each.iter()
    }
}
