use std::rc::Rc;

use super::checked_copies::CheckedCopies;
use super::copied_expr::CopiedExpr;
use super::copy_check_context::CopyCheckContext;
use super::copy_families::CopyFamilies;
use super::copy_family::CopyFamily;
use super::copy_key::CopyKey;
use super::copy_outcomes::CopyOutcomes;
use super::copy_plan::CopyPlan;
use crate::core::{BinderOrigin, BindingId, Expr};
use crate::source::Span;
use crate::types::program::{Definition, DefinitionGraph};

pub(in crate::types) struct CopyCheck<'c, C> {
    context: &'c mut C,
    plan: Rc<CopyPlan>,
}

struct CopiedReader {
    key: CopyKey,
    binding: BindingId,
    value: Expr,
    span: Span,
}

impl<'c, C: CopyCheckContext> CopyCheck<'c, C> {
    pub(in crate::types) fn new(context: &'c mut C) -> Self {
        let plan = context.copy_context().calls.plan();
        Self { context, plan }
    }

    pub(in crate::types) fn start(&mut self, readers: &[&Definition]) {
        if self.plan.copies().is_empty() {
            return;
        }
        let mut copied = self.copied(readers);
        let bindings: Vec<BindingId> = readers.iter().map(|reader| reader.binding).collect();
        for family in CopyFamilies::new(&self.plan).of(&bindings) {
            let (members, others) =
                (copied.into_iter()).partition(|copy| family.contains(&copy.key));
            copied = others;
            self.start_family(members);
        }
    }

    pub(in crate::types) fn finish(&mut self, graph: &DefinitionGraph) -> CheckedCopies {
        let context = std::mem::take(self.context.copy_context());
        let mut checked = CheckedCopies::new(Rc::clone(&self.plan), context.copied);
        let plan = Rc::clone(&self.plan);
        let mut outcomes = CopyOutcomes::new(&plan, graph);
        for family in context.families {
            self.finish_family(family, &mut outcomes, &mut checked);
        }
        self.context.report_copies(&outcomes.into_failures());
        checked
    }

    fn finish_family(
        &mut self,
        mut family: CopyFamily,
        outcomes: &mut CopyOutcomes,
        checked: &mut CheckedCopies,
    ) {
        let (keys, copies): (Vec<CopyKey>, Vec<BindingId>) = family.copies.into_iter().unzip();
        self.context.finish_copies(&copies, &mut family.checked);
        outcomes.finish_family(&keys, &family.checked.problems);
        if outcomes.has_failed(&keys) {
            checked.fail(&copies);
        }
        for (key, copy) in keys.into_iter().zip(copies) {
            if let Some(definition) = family.checked.typed.remove(&copy) {
                checked.add(key, definition);
            }
        }
    }

    fn copied(&mut self, readers: &[&Definition]) -> Vec<CopiedReader> {
        let mut copied = Vec::new();
        for reader in readers {
            for planned in Rc::clone(&self.plan).copies().of(reader.binding) {
                let binding = self.copied_binding(reader.binding);
                self.context.pin_copy(binding, planned);
                let copied_bindings = &mut self.context.copy_context().copied;
                copied_bindings.add(planned.key().clone(), binding);
                copied.push(CopiedReader {
                    key: planned.key().clone(),
                    binding,
                    value: CopiedExpr::new(self.context.copied_bindings()).of(reader.value),
                    span: reader.span,
                });
            }
        }
        copied
    }

    fn start_family(&mut self, members: Vec<CopiedReader>) {
        let definitions: Vec<Definition> = members.iter().map(CopiedReader::definition).collect();
        let checked = (self.context).start_copies(&definitions.iter().collect::<Vec<_>>());
        let copies = (members.iter()).map(|copy| (copy.key.clone(), copy.binding));
        let family = CopyFamily {
            copies: copies.collect(),
            checked,
        };
        self.context.copy_context().families.push(family);
    }

    fn copied_binding(&mut self, reader: BindingId) -> BindingId {
        let bindings = self.context.copied_bindings();
        let copy = bindings.add(bindings.get(reader).clone());
        bindings.set_origin(copy, BinderOrigin::Introduced);
        copy
    }
}

impl CopiedReader {
    fn definition(&self) -> Definition<'_> {
        Definition {
            binding: self.binding,
            value: &self.value,
            span: self.span,
        }
    }
}
