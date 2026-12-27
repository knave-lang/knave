use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    ClosureHolders, PassedCall, RustTypeTable, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub struct HolderResultTies<'p> {
    known: ResultTies<'p>,
    rust_types: &'p RustTypeTable,
}

impl<'p> HolderResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            known: ResultTies::new(program),
            rust_types: program.declarations.types().rust_types(),
        }
    }
}

impl CallTies for HolderResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.known.of(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        match &callee.ty {
            Type::Function(_, parameters, result)
                if self.closure_holders().include(result, self.rust_types) =>
            {
                KeptByResult::Arguments((0..parameters.len()).collect())
            }
            _ => self.known.kept_by_the_result_of(callee),
        }
    }

    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::AnyOpaque
    }
}
