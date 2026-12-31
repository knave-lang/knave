use rustc_hash::FxHashMap;

use super::constructor_parameter::ConstructorParameter;
use crate::core::BindingId;
use crate::types::declarations::{StoringConstructor, StructTable};
use crate::types::ty::{GenericId, Type};
use crate::types::typed::{
    TypedArgument, TypedDefinition, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram,
};

#[derive(Default)]
pub(super) struct GenericConstructors {
    shared: FxHashMap<BindingId, Vec<ConstructorParameter>>,
}

impl GenericConstructors {
    pub(super) fn among(typed: &TypedProgram) -> Self {
        let structs = typed.declarations.types().structs();
        let definitions = (typed.modules.iter()).flat_map(|module| &module.definitions);
        let shared = definitions
            .map(|definition| (definition.binding, Self::shared_by(definition, structs)))
            .filter(|(_, shared)| !shared.is_empty());
        Self {
            shared: shared.collect(),
        }
    }

    fn shared_by(definition: &TypedDefinition, structs: &StructTable) -> Vec<ConstructorParameter> {
        let is_constructor = (definition.value.lambda_value())
            .is_some_and(|lambda| StoringConstructor::of(lambda).is_some());
        match &definition.scheme.body {
            Type::Function(_, declared, built) if is_constructor => {
                (definition.scheme.params.iter())
                    .filter(|param| Self::is_shared_in(built, param.id, structs))
                    .filter_map(|param| ConstructorParameter::among(declared, param.id))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    fn is_shared_in(built: &Type, generic: GenericId, structs: &StructTable) -> bool {
        (structs.behind(built)).is_some_and(|built| {
            (built.definition).shares_argument(&Type::Generic(generic), built.arguments)
        })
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
