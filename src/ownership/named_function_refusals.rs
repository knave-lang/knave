use rustc_hash::{FxHashMap, FxHashSet};

use super::definition_refusals::DefinitionRefusals;
use crate::core::BindingId;
use crate::diagnostic::Diagnostic;
use crate::types::{NamedFunctionTypes, PassedCall, Type, TypedDefinition, TypedProgram};

pub struct NamedFunctionRefusals {
    types: FxHashMap<BindingId, NamedFunctionTypes>,
    reported: FxHashSet<BindingId>,
}

impl NamedFunctionRefusals {
    pub fn of(program: &TypedProgram) -> Self {
        let types = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .filter_map(|definition| {
                Some((definition.binding, NamedFunctionTypes::of(definition)?))
            })
            .collect();
        Self {
            types,
            reported: FxHashSet::default(),
        }
    }

    pub fn report(
        &mut self,
        program: &TypedProgram,
        parameters: &FxHashMap<BindingId, Vec<Type>>,
        refusals: DefinitionRefusals<'_>,
    ) -> Vec<Diagnostic> {
        let DefinitionRefusals {
            definition,
            diagnostics,
        } = refusals;
        if self.reported.contains(&definition.binding) {
            return Vec::new();
        }
        let types = self.types.get(&definition.binding);
        let Some((types, call)) = types.zip(definition.built_call()) else {
            return diagnostics;
        };
        let taken = Self::taken_parameters(definition, parameters);
        if diagnostics.is_empty() && !Self::changes_a_lent_argument(&call, taken) {
            return diagnostics;
        }
        match types.mismatch(program, definition.value.span, taken) {
            Some(mismatch) => {
                self.reported.insert(definition.binding);
                vec![mismatch]
            }
            None => diagnostics,
        }
    }

    fn taken_parameters<'t>(
        definition: &TypedDefinition,
        parameters: &'t FxHashMap<BindingId, Vec<Type>>,
    ) -> &'t [Type] {
        (definition.named_function())
            .and_then(|function| parameters.get(&function.binding))
            .map_or(&[], Vec::as_slice)
    }

    fn changes_a_lent_argument(call: &PassedCall<'_>, taken: &[Type]) -> bool {
        (taken.iter().zip(call.arguments)).any(|(taken, argument)| {
            matches!(taken, Type::Mut(..)) && matches!(argument.value.ty, Type::Ref(..))
        })
    }
}
