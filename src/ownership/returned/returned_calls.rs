use super::borrow_path::BorrowPath;
use super::generic_flow::GenericFlow;
use super::method_ties::MethodTies;
use crate::ownership::call_ties::CallTies;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    DefinitionTable, LifetimeTies, PassedCall, TemplateTies, Type, TypedExpr, TypedProgram,
};

pub struct ReturnedCalls<'p> {
    definitions: &'p DefinitionTable<'p>,
    ties: ResultTies<'p>,
    methods: MethodTies<'p>,
    path: BorrowPath<'p>,
}

impl<'p> ReturnedCalls<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            definitions,
            ties: ResultTies::new(program),
            methods: MethodTies::new(program),
            path: BorrowPath::new(program),
        }
    }

    pub fn ties(&self, call: PassedCall<'p>) -> Option<TemplateTies> {
        (self.methods.of(call.callee)).or_else(|| self.ties.of(call))
    }

    pub fn item_ties(&self, call: PassedCall<'p>) -> Option<TemplateTies> {
        let signature = (self.definitions.called_definition(call.callee))
            .map_or(&call.callee.ty, |definition| &definition.scheme.body);
        match signature {
            _ if call.arguments.len() == 1 => self.ties(call),
            Type::Function(_, parameters, items) => {
                let lent = LifetimeTies::lent_positions(parameters, items)?;
                Some(TemplateTies::new(&lent, &[]))
            }
            _ => None,
        }
    }

    pub fn flow(&self, callee: &TypedExpr) -> Option<GenericFlow<'p>> {
        let definition = self.definitions.called_definition(callee)?;
        GenericFlow::through(definition, self.path)
    }

    pub fn given_back_whole(&self, call: PassedCall<'p>) -> Vec<&'p TypedExpr> {
        (self.flow(call.callee)).map_or_else(Vec::new, |flow| flow.given_back_whole(call))
    }
}
