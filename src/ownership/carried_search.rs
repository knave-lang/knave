use rustc_hash::{FxHashMap, FxHashSet};

use super::aliases::LetAliases;
use super::call_signatures::CallSignatures;
use super::carried_closures::CarriedClosures;
use super::closure_uses::{ClosurePass, ClosureUses};
use super::names::ChangingFunctionNames;
use super::subtree::Subtree;
use crate::core::BindingId;
use crate::types::{
    ClosureKind, PassedCall, Type, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf,
    TypedProgram,
};

pub(super) struct CarriedSearch<'a> {
    pub(super) program: &'a TypedProgram,
    pub(super) function_parameters: &'a FxHashMap<BindingId, Vec<BindingId>>,
    pub(super) signatures: &'a CallSignatures,
    pub(super) written_kinds: &'a FxHashMap<BindingId, ClosureKind>,
}

impl<'a> CarriedSearch<'a> {
    pub(super) fn run(&self) -> CarriedClosures {
        self.carried().among(self.closures_that_functions_take())
    }

    fn closures_that_functions_take(&self) -> FxHashSet<BindingId> {
        let mut methods = ChangingFunctionNames::impl_methods(self.program);
        methods.extend(ChangingFunctionNames::default_methods(self.program));
        (self.definitions())
            .filter(|definition| !methods.contains(&definition.binding))
            .filter_map(|definition| match &definition.value.kind {
                TypedExprKind::Fn(lambda) => Some(&lambda.params),
                _ => None,
            })
            .flatten()
            .filter(|parameter| parameter.ty.holds_function())
            .map(|parameter| parameter.binding)
            .collect()
    }

    fn carried(&self) -> CarriedClosures {
        let mut uses = ClosureUses::default();
        for definition in self.definitions() {
            self.record_definition(definition, &mut uses);
        }
        if uses.callers.is_empty() {
            return CarriedClosures::default();
        }
        let parameters = uses.carried_among(self.parameters_of_inferred_kind());
        CarriedClosures::new(parameters, uses.callers)
    }

    fn definitions(&self) -> impl Iterator<Item = &'a TypedDefinition> + use<'a> {
        (self.program.modules.iter()).flat_map(|module| &module.definitions)
    }

    fn parameters_of_inferred_kind(&self) -> impl Iterator<Item = BindingId> {
        (self.function_parameters.values().flatten().copied())
            .filter(|parameter| !self.written_kinds.contains_key(parameter))
    }

    fn record_definition(&self, definition: &TypedDefinition, uses: &mut ClosureUses) {
        let expressions = Subtree::of(&definition.value);
        let aliases = LetAliases::in_expressions(&expressions);
        for expr in expressions {
            uses.called
                .extend(Self::callee(expr).and_then(|callee| Self::local(callee, &aliases)));
            for (argument, target) in self.passes(expr) {
                if target.is_some() {
                    uses.callers.insert(definition.binding);
                }
                if let Some(passed) = Self::local(argument, &aliases) {
                    uses.passes.push(ClosurePass { passed, target });
                }
            }
        }
    }

    fn local<'e>(value: &'e TypedExpr, aliases: &LetAliases<'e>) -> Option<BindingId> {
        match aliases.resolve(value).kind {
            TypedExprKind::Leaf(TypedLeaf::Local(binding)) => Some(binding),
            _ => None,
        }
    }

    fn callee(expr: &TypedExpr) -> Option<&TypedExpr> {
        PassedCall::of(expr).map(|call| call.callee)
    }

    fn passes<'e>(&self, expr: &'e TypedExpr) -> Vec<(&'e TypedExpr, Option<BindingId>)> {
        let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) else {
            return Vec::new();
        };
        let targets = self.parameters_of(callee);
        (arguments.iter().enumerate())
            .filter(|(_, argument)| matches!(argument.value.ty, Type::Function(..)))
            .filter(|(position, _)| !self.signatures.is_generic(callee, *position))
            .map(|(position, argument)| (&argument.value, targets.get(position).copied()))
            .collect()
    }

    fn parameters_of(&self, callee: &TypedExpr) -> &[BindingId] {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(function)) => {
                (self.function_parameters.get(function)).map_or(&[], Vec::as_slice)
            }
            _ => &[],
        }
    }
}
