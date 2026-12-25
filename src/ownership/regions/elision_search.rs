use rustc_hash::FxHashSet;

use super::definition_uses::DefinitionUses;
use super::function_uses::PassedFunction;
use crate::core::BindingId;
use crate::types::{Type, TypedBinder, TypedLambda};

pub(super) struct ElisionSearch<'s, 'a> {
    uses: &'s DefinitionUses<'a>,
    visited: FxHashSet<BindingId>,
}

impl<'s, 'a> ElisionSearch<'s, 'a> {
    pub(super) fn new(uses: &'s DefinitionUses<'a>) -> Self {
        Self {
            uses,
            visited: FxHashSet::default(),
        }
    }

    pub(super) fn reaches_from(&mut self, passes: &[PassedFunction]) -> bool {
        passes.iter().any(|passed| self.reaches(passed))
    }

    fn reaches(&mut self, passed: &PassedFunction) -> bool {
        let Some(lambda) = self.uses.lambda(passed.callee) else {
            return true;
        };
        match lambda.params.get(passed.position) {
            Some(param) if matches!(param.ty, Type::Function(..)) => {
                self.visited.insert(param.binding) && self.elides(passed.callee, lambda, param)
            }
            _ => true,
        }
    }

    fn elides(&mut self, callee: BindingId, lambda: &TypedLambda, param: &TypedBinder) -> bool {
        let uses = self.uses.of(callee, lambda);
        (uses.iter())
            .find(|function| function.function == param.binding)
            .is_some_and(|function| {
                function.lenders.is_none() || self.reaches_from(&function.passes)
            })
    }
}
