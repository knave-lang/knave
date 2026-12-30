use crate::ownership::loan_slots::{
    CalleeSignatures, FlowSource, FunctionLinks, PassedFunctions, SlotLinks,
};
use crate::types::{PassedCall, TypedExpr, TypedLambda};

pub struct PassedCallbacks<'e> {
    callee: &'e TypedExpr,
    by_position: Vec<Option<&'e TypedLambda>>,
    functions: PassedFunctions,
}

impl<'e> PassedCallbacks<'e> {
    pub fn of(
        call: PassedCall<'e>,
        closure_of: impl Fn(&'e TypedExpr) -> Option<&'e TypedLambda>,
    ) -> Self {
        let by_position: Vec<_> = (call.arguments.iter())
            .map(|argument| closure_of(&argument.value))
            .collect();
        let functions = (by_position.iter())
            .map(|callback| callback.map(|_| FunctionLinks::new(Vec::new())))
            .collect();
        Self {
            callee: call.callee,
            by_position,
            functions: PassedFunctions::new(functions),
        }
    }

    pub fn at(&self, position: usize) -> Option<&'e TypedLambda> {
        *self.by_position.get(position)?
    }

    pub fn links_from(&self, position: usize, signatures: &CalleeSignatures<'_>) -> SlotLinks {
        let source = match self.at(position) {
            Some(_) => FlowSource::ResultOfFunction(position),
            None => FlowSource::Argument(position),
        };
        signatures.links_through(self.callee, source, &self.functions)
    }
}
