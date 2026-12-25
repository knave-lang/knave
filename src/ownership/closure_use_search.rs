use rustc_hash::FxHashMap;

use super::aliases::LetAliases;
use super::closure_uses::ClosureUses;
use super::function_parameters::FunctionParameters;
use super::held_closures::CallSignatures;
use super::subtree::Subtree;
use crate::core::BindingId;
use crate::types::{
    PassedCall, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedModule,
};

pub(super) struct ClosureUseSearch<'a> {
    parameters: &'a FunctionParameters,
    signatures: &'a CallSignatures<'a>,
    uses: ClosureUses,
    alias_origins: FxHashMap<BindingId, BindingId>,
}

impl<'a> ClosureUseSearch<'a> {
    pub(super) fn new(
        parameters: &'a FunctionParameters,
        signatures: &'a CallSignatures<'a>,
    ) -> Self {
        Self {
            parameters,
            signatures,
            uses: ClosureUses::default(),
            alias_origins: FxHashMap::default(),
        }
    }

    pub(super) fn over(mut self, modules: &[TypedModule]) -> Self {
        for definition in modules.iter().flat_map(|module| &module.definitions) {
            self.search(definition);
        }
        self
    }

    pub(super) fn parameters(&self) -> impl Iterator<Item = BindingId> {
        self.parameters.all()
    }

    pub(super) fn uses(&self) -> &ClosureUses {
        &self.uses
    }

    pub(super) fn into_alias_origins(self) -> FxHashMap<BindingId, BindingId> {
        self.alias_origins
    }

    fn search(&mut self, definition: &TypedDefinition) {
        let expressions = Subtree::of(&definition.value);
        let aliases = LetAliases::in_expressions(&expressions);
        if Self::takes_function(definition) {
            self.alias_origins.extend(aliases.origins());
        }
        for call in expressions.into_iter().filter_map(PassedCall::of) {
            if matches!(&call.callee.ty, Type::Function(_, _, result) if matches!(**result, Type::Function(..)))
            {
                self.uses.record_receiver(definition);
            }
            if let Some(called) = Self::local(call.callee, &aliases) {
                self.uses.record_call(called);
            }
            for (argument, target) in self.passes(&call, &aliases) {
                if target.is_some() {
                    self.uses.record_caller(definition);
                }
                if let Some(passed) = Self::local(argument, &aliases) {
                    self.uses.record_pass(passed, target);
                }
            }
        }
    }

    fn takes_function(definition: &TypedDefinition) -> bool {
        (definition.value.ty.parameters().into_iter().flatten())
            .any(|parameter| matches!(parameter, Type::Function(..)))
    }

    fn passes<'e>(
        &self,
        call: &PassedCall<'e>,
        aliases: &LetAliases<'e>,
    ) -> Vec<(&'e TypedExpr, Option<BindingId>)> {
        let callee = aliases.resolve(call.callee);
        (call.arguments.iter().enumerate())
            .filter(|(_, argument)| matches!(argument.value.ty, Type::Function(..)))
            .filter(|(position, _)| !self.signatures.is_generic(callee, *position))
            .map(|(position, argument)| (&argument.value, self.parameters.target(callee, position)))
            .collect()
    }

    fn local<'e>(value: &'e TypedExpr, aliases: &LetAliases<'e>) -> Option<BindingId> {
        match aliases.resolve(value).kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(binding),
            _ => None,
        }
    }
}
