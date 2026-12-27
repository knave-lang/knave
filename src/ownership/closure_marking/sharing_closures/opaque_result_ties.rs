use crate::ownership::call_ties::CallTies;
use crate::ownership::kept_by_result::KeptByResult;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    ClosureHolders, OpaqueTypes, PassedCall, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub struct OpaqueResultTies<'p> {
    known: ResultTies<'p>,
    opaque: OpaqueTypes<'p>,
}

impl<'p> OpaqueResultTies<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            known: ResultTies::new(program),
            opaque: OpaqueTypes::new(program.declarations.types().rust_types()),
        }
    }
}

impl CallTies for OpaqueResultTies<'_> {
    fn of(&self, call: PassedCall<'_>) -> Option<TemplateTies> {
        self.known.of(call)
    }

    fn kept_by_the_result_of(&self, callee: &TypedExpr) -> KeptByResult {
        match &callee.ty {
            Type::Function(_, parameters, result) if self.opaque.occur_in(result) => {
                KeptByResult::Arguments((0..parameters.len()).collect())
            }
            _ => self.known.kept_by_the_result_of(callee),
        }
    }

    fn closure_holders(&self) -> ClosureHolders {
        ClosureHolders::AnyOpaque
    }
}
