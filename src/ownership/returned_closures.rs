use super::lambda_address::LambdaAddress;
use super::lambda_nesting::LambdaNesting;
use super::returning::Returning;
use crate::types::{ReturnedValues, TypedExpr, TypedLambda, TypedProgram};

pub struct ClosuresReturnedBy<'p> {
    pub returning: Returning<'p>,
    pub closures: Vec<&'p TypedExpr>,
    undecided: Vec<LambdaAddress>,
}

pub struct ReturnedClosures<'p> {
    nesting: LambdaNesting<'p>,
    each: Vec<ClosuresReturnedBy<'p>>,
}

impl<'p> ReturnedClosures<'p> {
    pub fn in_program(program: &'p TypedProgram) -> Self {
        let nesting = LambdaNesting::of(program);
        let escaping = EscapingClosures::new(program);
        let each = nesting
            .lambdas()
            .filter_map(|returning| escaping.from(returning))
            .collect();
        Self { nesting, each }
    }

    pub fn nesting(&self) -> &LambdaNesting<'p> {
        &self.nesting
    }

    pub fn iter(&self) -> impl Iterator<Item = &ClosuresReturnedBy<'p>> {
        self.each.iter()
    }

    pub fn are_decided(&self) -> bool {
        self.each
            .iter()
            .all(|returned| returned.undecided.is_empty())
    }

    pub fn functions_with_undecided_closures(&self) -> Vec<&'p TypedLambda> {
        let mut functions: Vec<&TypedLambda> = Vec::new();
        for returned in self.each.iter().filter(|each| !each.undecided.is_empty()) {
            let function = self.nesting.outermost_around(returned.returning.lambda());
            if !functions.iter().any(|found| std::ptr::eq(*found, function)) {
                functions.push(function);
            }
        }
        functions
    }

    pub fn without(
        mut self,
        program: &TypedProgram,
        is_sharing: impl Fn(&TypedLambda) -> bool,
    ) -> Self {
        for returned in &mut self.each {
            returned.pass_over_undecided(program, &is_sharing);
        }
        self.each.retain(|returned| !returned.closures.is_empty());
        self
    }
}

impl ClosuresReturnedBy<'_> {
    fn pass_over_undecided(
        &mut self,
        program: &TypedProgram,
        is_passed_over: impl Fn(&TypedLambda) -> bool,
    ) {
        self.closures = ReturnedValues::through_opaque_values(program, |closure| {
            self.undecided.contains(&LambdaAddress::of(closure)) && is_passed_over(closure)
        })
        .closures(self.returning.lambda());
    }
}

struct EscapingClosures<'p> {
    known: ReturnedValues<'p>,
    possible: ReturnedValues<'p>,
}

impl<'p> EscapingClosures<'p> {
    fn new(program: &'p TypedProgram) -> Self {
        Self {
            known: ReturnedValues::new(program),
            possible: ReturnedValues::through_opaque_values(program, |_| false),
        }
    }

    fn from(&self, returning: Returning<'p>) -> Option<ClosuresReturnedBy<'p>> {
        let closures = self.possible.closures(returning.lambda());
        if closures.is_empty() {
            return None;
        }
        let known = self.known.closures(returning.lambda());
        let undecided = (closures.iter())
            .filter(|closure| !known.iter().any(|value| std::ptr::eq(*value, **closure)))
            .filter_map(|closure| closure.lambda_value().map(LambdaAddress::of))
            .collect();
        Some(ClosuresReturnedBy {
            returning,
            closures,
            undecided,
        })
    }
}
