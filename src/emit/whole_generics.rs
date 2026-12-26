use super::signature_slot::SignatureSlot;
use crate::types::{GenericParam, Type};

#[derive(Default)]
pub(super) struct WholeGenerics {
    parameters: Vec<Option<usize>>,
    result: Option<usize>,
}

impl WholeGenerics {
    const BRANCH_TYPE: usize = 0;

    pub(super) fn new(parameters: Vec<Option<usize>>, result: Option<usize>) -> Self {
        Self { parameters, result }
    }

    pub(super) fn of_branches(count: usize) -> Self {
        Self {
            parameters: vec![Some(Self::BRANCH_TYPE); count],
            result: Some(Self::BRANCH_TYPE),
        }
    }

    pub(super) fn of_function(generics: &[GenericParam], function: &Type) -> Option<Self> {
        let Type::Function(_, parameters, result) = function else {
            return None;
        };
        let whole = |ty: &Type| {
            (generics.iter())
                .position(|each| matches!(ty.referent(), Type::Generic(id) if *id == each.id))
        };
        Some(Self {
            parameters: parameters.iter().map(whole).collect(),
            result: whole(result),
        })
    }

    pub(super) fn at(&self, slot: SignatureSlot) -> Option<usize> {
        match slot {
            SignatureSlot::Parameter(position) => self.parameters.get(position).copied().flatten(),
            SignatureSlot::Result => self.result,
        }
    }
}
