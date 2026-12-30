use rustc_hash::FxHashMap;

use super::shared_parameter::SharedParameter;
use crate::core::BindingId;
use crate::types::structs::StoringConstructor;
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{
    TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Default)]
pub(super) struct GenericConstructors {
    shared: FxHashMap<BindingId, Vec<SharedParameter>>,
}

impl GenericConstructors {
    pub(super) fn among(typed: &TypedProgram) -> Self {
        let definitions = (typed.modules.iter()).flat_map(|module| &module.definitions);
        let shared = definitions
            .map(|definition| (definition.binding, Self::shared_by(definition)))
            .filter(|(_, shared)| !shared.is_empty());
        Self {
            shared: shared.collect(),
        }
    }

    fn shared_by(definition: &TypedDefinition) -> Vec<SharedParameter> {
        let constructor = (definition.value.lambda_value()).and_then(StoringConstructor::of);
        match constructor.and(definition.scheme.body.parameters()) {
            Some(declared) => (definition.scheme.params.iter())
                .filter_map(|param| SharedParameter::among(declared, param.id))
                .collect(),
            None => Vec::new(),
        }
    }

    pub(super) fn record_call(&mut self, callee: &TypedExpr, arguments: &[TypedArgument]) {
        let TypedExprKind::Leaf(TypedLeaf::Global(called, _)) = &callee.kind else {
            return;
        };
        for parameter in self.shared.get_mut(called).into_iter().flatten() {
            parameter.record_call(arguments);
        }
    }

    pub(super) fn unless_refused(
        self,
        agreed: &FxHashMap<BindingId, FxHashMap<GenericId, Type>>,
    ) -> Self {
        let is_refused = (self.shared.iter()).any(|(constructor, shared)| {
            let types = agreed.get(constructor);
            types.is_some_and(|types| shared.iter().any(|found| found.is_refused(types)))
        });
        if is_refused { Self::default() } else { self }
    }

    pub(super) fn stay_generic(&self, constructor: BindingId, param: GenericId, ty: &Type) -> bool {
        let shared = self.shared.get(&constructor);
        matches!(ty, Type::Function(..))
            && shared.is_some_and(|shared| shared.iter().any(|found| found.is(param)))
    }
}
