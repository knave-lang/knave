mod assemblies;
mod assembly;
mod assembly_form;
mod expected_type_search;
mod function_places;
mod function_source;
mod sharing_structs;
mod untyped_locals;
mod untyped_positions;

pub(super) use assemblies::Assemblies;
pub(super) use sharing_structs::SharingStructs;

use rustc_hash::FxHashSet;

use crate::source::Span;
use crate::types::{Type, TypedDefinition, TypedExpr};
use expected_type_search::ExpectedTypeSearch;

#[derive(Default)]
pub(super) struct SharedFunctions {
    cast: FxHashSet<Span>,
}

impl SharedFunctions {
    pub(super) fn of(assemblies: Assemblies, definition: &TypedDefinition) -> Self {
        if !assemblies.may_share_functions() {
            return Self::default();
        }
        let expected = assemblies.emitted_type(definition);
        Self {
            cast: ExpectedTypeSearch::new(assemblies, &definition.value)
                .functions_to_cast(&expected),
        }
    }

    pub(super) fn need_type_at(&self, value: &TypedExpr) -> bool {
        matches!(value.ty, Type::Function(..)) && self.cast.contains(&value.span)
    }
}
