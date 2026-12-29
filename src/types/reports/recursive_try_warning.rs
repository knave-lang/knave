use rustc_hash::FxHashSet;

use crate::core::{BindingArena, BindingId};
use crate::diagnostic::Diagnostic;
use crate::source::Span;
use crate::types::prelude_definitions::PreludeDefinitions;
use crate::types::problems::TypeProblems;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf};

pub(in crate::types) struct RecursiveTryWarning<'a> {
    recursive_group: &'a [BindingId],
    bindings: &'a BindingArena,
    prelude: &'a PreludeDefinitions,
}

impl<'a> RecursiveTryWarning<'a> {
    pub(in crate::types) fn new(
        recursive_group: &'a [BindingId],
        bindings: &'a BindingArena,
        prelude: &'a PreludeDefinitions,
    ) -> Self {
        Self {
            recursive_group,
            bindings,
            prelude,
        }
    }

    pub(in crate::types) fn report_once(
        &self,
        value: &TypedExpr,
        span: Span,
        reported_groups: &mut FxHashSet<BindingId>,
    ) -> Option<Result<(), Diagnostic>> {
        let called = self.recursive_callee(value)?;
        let group = self.recursive_group.iter().copied().min()?;
        if !reported_groups.insert(group) {
            return Some(Ok(()));
        }
        Some(Err(self.unknown_recursive_problem(called, span)))
    }

    fn recursive_callee(&self, value: &TypedExpr) -> Option<BindingId> {
        let TypedExprKind::Call(callee, _) = &value.kind else {
            return None;
        };
        let TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) = &callee.kind else {
            return None;
        };
        self.recursive_group.contains(binding).then_some(*binding)
    }

    fn unknown_recursive_problem(&self, called: BindingId, span: Span) -> Diagnostic {
        let called_name = self.bindings.get(called).name();
        let names: Vec<String> = self
            .recursive_group
            .iter()
            .map(|binding| self.bindings.get(*binding).name().to_string())
            .collect();
        let hides_prelude = self
            .prelude
            .prelude_defines_value(called_name, self.bindings);
        TypeProblems::try_needs_unknown_recursive(called_name, &names, hides_prelude, span)
    }
}
