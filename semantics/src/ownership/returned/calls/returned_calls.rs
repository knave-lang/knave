use super::call_flow::CallFlow;
use super::method_ties::MethodTies;
use super::returned_arguments::ReturnedArguments;
use super::returned_callback::ReturnedCallback;
use crate::ownership::call_ties::CallTies;
use crate::ownership::regions::UserRust;
use crate::ownership::result_ties::ResultTies;
use crate::ownership::returned::flows::GenericFlows;
use crate::types::{
    DefinitionTable, LifetimeTies, PassedCall, TemplateTies, Type, TypedArgument, TypedExpr,
    TypedProgram,
};

pub struct ReturnedCalls<'p> {
    definitions: &'p DefinitionTable<'p>,
    ties: ResultTies<'p>,
    methods: MethodTies<'p>,
    flows: GenericFlows<'p>,
    user_rust: UserRust<'p>,
}

impl<'p> ReturnedCalls<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            definitions,
            ties: ResultTies::new(program),
            methods: MethodTies::new(program),
            flows: GenericFlows::new(program, definitions),
            user_rust: UserRust::of(program),
        }
    }

    pub fn returned_by(&self, call: PassedCall<'p>) -> ReturnedArguments<'p> {
        let mut returned = self.flow_through(call.callee).returned_from(call.arguments);
        returned.callbacks.extend(ReturnedCallback::callee_of(call));
        returned
    }

    pub fn returned_in_items_of(&self, call: PassedCall<'p>) -> ReturnedArguments<'p> {
        self.flow_of(call.callee, self.item_ties(call))
            .returned_from(call.arguments)
    }

    pub fn flow_through(&self, callee: &'p TypedExpr) -> CallFlow<'p> {
        self.flow_of(callee, self.ties(callee))
    }

    pub fn tied_arguments_of(&self, call: PassedCall<'p>) -> Vec<&'p TypedArgument> {
        let Some(ties) = self.ties.of(call) else {
            return Vec::new();
        };
        (call.arguments.iter().enumerate())
            .filter(|(position, _)| ties.tie_at(*position).is_some())
            .map(|(_, argument)| argument)
            .collect()
    }

    fn flow_of(&self, callee: &'p TypedExpr, ties: Option<TemplateTies>) -> CallFlow<'p> {
        let known_ties = ties.filter(|_| !self.user_rust.implements(callee));
        CallFlow::new(callee, known_ties, self.flows.through(callee))
    }

    fn ties(&self, callee: &TypedExpr) -> Option<TemplateTies> {
        let arguments = &[];
        (self.methods.of(callee)).or_else(|| self.ties.of(PassedCall { callee, arguments }))
    }

    fn item_ties(&self, call: PassedCall<'p>) -> Option<TemplateTies> {
        let signature = (self.definitions.called_definition(call.callee))
            .map_or(&call.callee.ty, |definition| &definition.scheme.body);
        match signature {
            _ if call.arguments.len() == 1 => self.ties(call.callee),
            Type::Function(_, parameters, items) => {
                let lent = LifetimeTies::lent_positions(parameters, items)?;
                Some(TemplateTies::new(&lent, &[]))
            }
            _ => None,
        }
    }
}
