use super::method_ties::MethodTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{TemplateTies, TypedExpr, TypedProgram};

pub struct LoanTies<'p> {
    results: ResultTies<'p>,
    methods: MethodTies<'p>,
}

impl<'p> LoanTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            results: ResultTies::new(program),
            methods: MethodTies::new(program),
        }
    }

    pub fn of(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        self.results.of(callee).or_else(|| self.methods.of(callee))
    }

    pub fn of_results(&self) -> &ResultTies<'p> {
        &self.results
    }
}
