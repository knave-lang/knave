use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::types::{Type, TypedDefinition};

#[derive(Default)]
pub(super) struct CarriedClosures {
    parameters: FxHashSet<BindingId>,
    callers: FxHashSet<BindingId>,
    returned_positions: FxHashMap<BindingId, Vec<usize>>,
}

impl CarriedClosures {
    pub(super) fn new(parameters: FxHashSet<BindingId>, callers: FxHashSet<BindingId>) -> Self {
        Self {
            parameters,
            callers,
            returned_positions: FxHashMap::default(),
        }
    }

    pub(super) fn returned_by<'p>(
        self,
        definitions: impl Iterator<Item = &'p TypedDefinition>,
    ) -> Self {
        let returned_positions = definitions
            .map(|definition| {
                let positions = Self::positions_of_result(&definition.scheme.body);
                (definition.binding, positions)
            })
            .filter(|(_, positions)| !positions.is_empty())
            .collect();
        Self {
            returned_positions,
            ..self
        }
    }

    fn positions_of_result(function: &Type) -> Vec<usize> {
        match function {
            Type::Function(_, parameters, result) if matches!(**result, Type::Generic(_)) => {
                (parameters.iter().enumerate())
                    .filter(|(_, parameter)| *parameter == &**result)
                    .map(|(position, _)| position)
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    pub(super) fn contains(&self, parameter: BindingId) -> bool {
        self.parameters.contains(&parameter)
    }

    pub(super) fn are_passed_in(&self, definition: &TypedDefinition) -> bool {
        self.callers.contains(&definition.binding)
    }

    pub(super) fn returned_positions(&self, function: BindingId) -> &[usize] {
        (self.returned_positions.get(&function)).map_or(&[], Vec::as_slice)
    }
}
