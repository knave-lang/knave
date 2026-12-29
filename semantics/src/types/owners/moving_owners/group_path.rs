use std::collections::VecDeque;

use super::owner_pass::CallerStep;
use crate::core::BindingId;
use crate::types::program_definitions::ProgramDefinitions;
use crate::types::ty::GenericId;
use crate::types::typed::{TypedDefinition, TypedExpr, TypedProgram};

pub(super) struct GroupPath<'p> {
    owner: GenericId,
    members: Vec<&'p TypedDefinition>,
}

impl<'p> GroupPath<'p> {
    pub(super) fn through(program: &'p TypedProgram, owner: GenericId) -> Self {
        Self {
            owner,
            members: ProgramDefinitions::new(program)
                .generic_over(owner)
                .collect(),
        }
    }

    pub(super) fn steps(&self, entered: BindingId, reached: BindingId) -> Vec<CallerStep> {
        let mut unvisited = self.members.clone();
        unvisited.retain(|member| member.binding != reached);
        let mut pending = VecDeque::from([(reached, Vec::new())]);
        while let Some((callee, steps)) = pending.pop_front() {
            if callee == entered {
                return steps;
            }
            for caller in unvisited.extract_if(.., |member| Self::uses(&member.value, callee)) {
                let step = CallerStep {
                    caller: caller.binding,
                    generic: self.owner,
                    callee,
                };
                let steps = std::iter::once(step).chain(steps.iter().cloned());
                pending.push_back((caller.binding, steps.collect()));
            }
        }
        Vec::new()
    }

    fn uses(expr: &TypedExpr, function: BindingId) -> bool {
        (expr.function_value()).is_some_and(|named| named.binding == function)
            || (expr.children().into_iter()).any(|child| Self::uses(child, function))
    }
}
