use crate::types::TypedExpr;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Emission {
    LeftOut,
    Possible,
    Certain,
}

pub struct EmittedArgument<'e> {
    value: &'e TypedExpr,
    emission: Emission,
}

impl<'e> EmittedArgument<'e> {
    pub fn new(value: &'e TypedExpr, emission: Emission) -> Self {
        Self { value, emission }
    }

    pub fn emitted_at_least(&self, emission: Emission) -> Option<&'e TypedExpr> {
        (self.emission >= emission).then_some(self.value)
    }
}
