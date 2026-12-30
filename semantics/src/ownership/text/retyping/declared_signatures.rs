use rustc_hash::FxHashMap;

use super::slot_types::SlotTypes;
use crate::core::BindingId;
use crate::ownership::text::slot_owner::SlotOwner;
use crate::ownership::text::written_bindings::WrittenBindings;
use crate::types::{Type, TypedDefinition, TypedExprKind, TypedModule};

pub struct DeclaredSignature {
    pub written: Type,
    pub decided: Type,
}

impl DeclaredSignature {
    pub fn is_settled(&self) -> bool {
        self.written != self.decided
    }
}

pub struct DeclaredSignatures {
    definitions: FxHashMap<BindingId, DeclaredSignature>,
}

impl DeclaredSignatures {
    pub fn of(
        (modules, written): (&[TypedModule], &WrittenBindings),
        slots: SlotTypes<'_, '_>,
    ) -> Self {
        let definitions = (modules.iter())
            .flat_map(|module| &module.definitions)
            .map(|definition| {
                let declared = written.trait_method(definition.binding);
                let signature = match declared {
                    Some(declared) if declared == definition.binding => {
                        Self::trait_method(definition, slots)
                    }
                    _ => Self::signature(definition, slots),
                };
                (definition.binding, signature)
            })
            .collect();
        Self { definitions }
    }

    pub fn of_definition(&self, binding: BindingId) -> Option<&DeclaredSignature> {
        self.definitions.get(&binding)
    }

    fn trait_method(definition: &TypedDefinition, slots: SlotTypes<'_, '_>) -> DeclaredSignature {
        let written = definition.scheme.body.clone();
        let decided = slots.decided(&SlotOwner::TraitMethod(definition.binding), &written);
        DeclaredSignature { written, decided }
    }

    fn signature(definition: &TypedDefinition, slots: SlotTypes<'_, '_>) -> DeclaredSignature {
        let written = definition.scheme.body.clone();
        let decided = match (&definition.value.kind, &written) {
            (TypedExprKind::Fn(lambda), Type::Function(kind, parameters, result)) => {
                let parameters = (lambda.params.iter().zip(parameters))
                    .map(|(binder, ty)| slots.decided(&SlotOwner::Parameter(binder.binding), ty))
                    .collect();
                let result = slots.decided(&SlotOwner::Result(definition.binding), result);
                Type::Function(*kind, parameters, Box::new(result))
            }
            (_, Type::Function(..)) => written.clone(),
            _ => slots.decided(&SlotOwner::Global(definition.binding), &written),
        };
        DeclaredSignature { written, decided }
    }
}
