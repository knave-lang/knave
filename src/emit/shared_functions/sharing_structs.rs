use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::emit::type_position::TypePosition;
use crate::types::{StoringConstructor, StructTable, TypedLambda};

pub(in crate::emit) struct SharingStructs {
    structs: FxHashSet<BindingId>,
}

impl SharingStructs {
    pub(in crate::emit) fn among(structs: &StructTable) -> Self {
        let sharing = (structs.iter()).filter(|(_, structure)| structure.shares_a_parameter());
        Self {
            structs: sharing.map(|(binding, _)| binding).collect(),
        }
    }

    pub(in crate::emit) fn parameter_position(&self, function: &TypedLambda) -> TypePosition {
        let constructor = StoringConstructor::of(function);
        if constructor.is_some_and(|constructor| self.contain(constructor.owner())) {
            TypePosition::SharingSignature
        } else {
            TypePosition::Signature
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.structs.is_empty()
    }

    pub(super) fn contain(&self, structure: BindingId) -> bool {
        self.structs.contains(&structure)
    }
}
