use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::{ProgramDefinitions, ReturnedValues, TypedExprKind, TypedProgram};

pub struct ReturnedCaptures {
    captured: FxHashSet<BindingId>,
}

impl ReturnedCaptures {
    pub fn of(program: &TypedProgram) -> Self {
        let values = ReturnedValues::new(program);
        let mut captured = FxHashSet::default();
        for definition in ProgramDefinitions::new(program).judged() {
            if let TypedExprKind::Fn(lambda) = &definition.value.kind {
                for closure in values.closures(lambda) {
                    captured.extend(Subtree::outer_locals(&Subtree::of(closure)));
                }
            }
        }
        Self { captured }
    }

    pub fn hold_any_of(&self, parameters: &FxHashSet<BindingId>) -> bool {
        !self.captured.is_disjoint(parameters)
    }
}
