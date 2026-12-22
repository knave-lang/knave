use rustc_hash::FxHashSet;

use super::function_pointers::FunctionPointers;
use super::plan::EmitPlan;
use super::pointer_signature::PointerSignature;
use crate::core::BindingId;
use crate::types::TypedProgram;

pub(super) struct PointerCandidates;

impl PointerCandidates {
    pub(super) fn of(program: &TypedProgram, plan: &EmitPlan) -> FunctionPointers {
        let signatures = (Self::named_functions(plan).into_iter())
            .filter_map(|function| {
                let definition = plan.definition(function)?;
                Some((function, PointerSignature::of(program, definition)?))
            })
            .collect();
        FunctionPointers::new(signatures)
    }

    fn named_functions(plan: &EmitPlan) -> FxHashSet<BindingId> {
        (plan.reached().iter())
            .filter_map(|binding| plan.definition(*binding))
            .filter_map(|definition| Some((definition.binding, definition.named_function()?)))
            .flat_map(|(name, function)| [name, function.binding])
            .collect()
    }
}
