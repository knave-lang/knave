use rustc_hash::FxHashSet;

use crate::core::{BindingId, StructDerives};
use crate::ownership::InPlaceChanges;
use crate::types::TypedProgram;

pub(super) struct ChangedCopies;

impl ChangedCopies {
    pub(super) fn of(typed: &TypedProgram) -> FxHashSet<BindingId> {
        InPlaceChanges::of(typed)
            .into_iter()
            .filter(|binding| {
                Self::is_inferred_copy_struct(typed, *binding)
                    || Self::is_inferred_copy_enum(typed, *binding)
            })
            .collect()
    }

    fn is_inferred_copy_struct(typed: &TypedProgram, binding: BindingId) -> bool {
        let structs = typed.declarations.types().structs();
        structs.get(binding).is_some_and(|definition| {
            definition.written_derive.is_none() && definition.derives.contains(&StructDerives::COPY)
        })
    }

    fn is_inferred_copy_enum(typed: &TypedProgram, binding: BindingId) -> bool {
        let enums = typed.declarations.types().enums();
        enums.get(binding).is_some_and(|definition| {
            definition.written_derive.is_none() && definition.derives.contains(&StructDerives::COPY)
        })
    }
}
