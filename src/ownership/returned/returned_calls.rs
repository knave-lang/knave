use super::call_flow::CallFlow;
use super::generic_flows::GenericFlows;
use super::method_ties::MethodTies;
use super::returned_arguments::ReturnedArguments;
use super::returned_callback::ReturnedCallback;
use crate::ownership::call_ties::CallTies;
use crate::ownership::regions::UserRust;
use crate::ownership::result_ties::ResultTies;
use crate::types::{
    DefinitionTable, LifetimeTies, PassedCall, TemplateTies, Type, TypedArgument, TypedProgram,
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
        let mut returned = self.flow_of(call, self.ties(call)).returned();
        returned.callbacks.push(ReturnedCallback::callee_of(call));
        returned
    }

    pub fn returned_in_items_of(&self, call: PassedCall<'p>) -> ReturnedArguments<'p> {
        self.flow_of(call, self.item_ties(call)).returned()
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

    fn flow_of(&self, call: PassedCall<'p>, ties: Option<TemplateTies>) -> CallFlow<'p> {
        let known_ties = ties.filter(|_| !self.user_rust.implements(call.callee));
        CallFlow::new(call, known_ties, self.flows.through(call.callee))
    }

    fn ties(&self, call: PassedCall<'p>) -> Option<TemplateTies> {
        (self.methods.of(call.callee)).or_else(|| self.ties.of(call))
    }

    fn item_ties(&self, call: PassedCall<'p>) -> Option<TemplateTies> {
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
}
