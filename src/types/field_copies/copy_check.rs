use rustc_hash::FxHashMap;

use super::checked_copies::CheckedCopies;
use super::copied_expr::CopiedExpr;
use super::copy_check_context::CopyCheckContext;
use super::copy_plan::CopyPlan;
use super::planned_copy::PlannedCopy;
use crate::core::{BinderOrigin, BindingId};
use crate::diagnostic::Diagnostics;
use crate::types::graph::{Definition, DefinitionGraph};
use crate::types::typed::TypedDefinition;

pub(in crate::types) struct CopyCheck<'c, C> {
    context: &'c mut C,
    plan: &'c CopyPlan,
}

impl<'c, C: CopyCheckContext> CopyCheck<'c, C> {
    pub(in crate::types) fn new(context: &'c mut C, plan: &'c CopyPlan) -> Self {
        Self { context, plan }
    }

    pub(in crate::types) fn check(&mut self, graph: &DefinitionGraph) -> CheckedCopies {
        let mut checked = CheckedCopies::new(self.plan.copying().clone());
        if self.plan.copies().is_empty() {
            return checked;
        }
        let readers: FxHashMap<BindingId, &Definition> = (graph.definitions().iter())
            .map(|definition| (definition.binding, definition))
            .collect();
        let mut failures = Vec::new();
        for copy in self.plan.copies() {
            let (definition, problems) = self.checked(copy, readers[&copy.key.reader]);
            failures.push((copy, problems));
            if let Some(definition) = definition {
                checked.add(copy.key.clone(), definition);
            }
        }
        self.context.report_copies(&failures);
        checked
    }

    fn checked(
        &mut self,
        copy: &PlannedCopy,
        reader: &Definition,
    ) -> (Option<TypedDefinition>, Diagnostics) {
        let binding = self.copied_binding(reader.binding);
        let value = CopiedExpr::new(self.context.copied_bindings()).of(reader.value);
        let definition = Definition {
            binding,
            value: &value,
            span: reader.span,
        };
        self.context.check_copy(copy, &definition)
    }

    fn copied_binding(&mut self, reader: BindingId) -> BindingId {
        let bindings = self.context.copied_bindings();
        let copy = bindings.add(bindings.get(reader).clone());
        bindings.set_origin(copy, BinderOrigin::Introduced);
        copy
    }
}
