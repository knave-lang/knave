use rustc_hash::{FxHashMap, FxHashSet};

use super::type_holes::TypeHoles;
use crate::source::Span;
use crate::types::ty::{GenericId, Type};

#[derive(Default)]
pub(in crate::types::stated_types) struct TypeArgumentHoles {
    arguments: Vec<TypeArgumentHole>,
}

struct TypeArgumentHole {
    function: Span,
    parameter: GenericId,
    argument: Type,
}

impl TypeArgumentHoles {
    pub(in crate::types::stated_types) fn add(
        &mut self,
        function: Span,
        arguments: &FxHashMap<GenericId, Type>,
    ) {
        let arguments = arguments
            .iter()
            .map(|(parameter, argument)| TypeArgumentHole {
                function,
                parameter: *parameter,
                argument: argument.clone(),
            });
        self.arguments.extend(arguments);
    }

    pub(in crate::types::stated_types) fn filled(
        &self,
        holes: &TypeHoles,
    ) -> FxHashSet<(Span, GenericId)> {
        (self.arguments.iter())
            .filter(|hole| holes.is_filled(&hole.argument))
            .map(|hole| (hole.function, hole.parameter))
            .collect()
    }
}
