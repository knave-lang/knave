use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{ArgumentUse, ArgumentUses, BindingId};
use crate::types::{
    ClosureKind, TemplateBorrows, TypedExpr, TypedExprKind, TypedLeaf, TypedModule, TypedProgram,
};

pub(super) struct ClosurePasses<'a> {
    templates: &'a TemplateBorrows,
    borrowed_parameters: &'a FxHashMap<BindingId, FxHashSet<BindingId>>,
    parameters: FxHashMap<BindingId, Vec<BindingId>>,
}

impl<'a> ClosurePasses<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            templates: &program.templates.borrows,
            borrowed_parameters: &program.ownership.lambdas.borrowing,
            parameters: FxHashMap::default(),
        }
    }

    pub(super) fn of_every_closure(mut self, modules: &[TypedModule]) -> Self {
        if self.borrowed_parameters().next().is_some() {
            (modules.iter())
                .flat_map(|module| &module.definitions)
                .flat_map(|definition| definition.value.let_bindings())
                .for_each(|(closure, value)| self.record(closure.binding, value));
        }
        self
    }

    fn borrowed_parameters(&self) -> impl Iterator<Item = BindingId> {
        self.borrowed_parameters.values().flatten().copied()
    }

    pub(super) fn strongest_kind(&self, parameter: BindingId) -> ClosureKind {
        if (self.borrowed_parameters()).any(|borrowed| borrowed == parameter) {
            ClosureKind::FnMut
        } else {
            ClosureKind::FnOnce
        }
    }

    pub(super) fn record(&mut self, closure: BindingId, value: &TypedExpr) {
        if let Some(lambda) = value.lambda_value() {
            let parameters = lambda.params.iter().map(|parameter| parameter.binding);
            self.parameters.insert(closure, parameters.collect());
        }
    }

    pub(super) fn may_lend(&self, callee: &TypedExpr, position: usize) -> bool {
        matches!(
            self.use_of(callee, position),
            ArgumentUse::Lent | ArgumentUse::Cloned | ArgumentUse::Unknown
        )
    }

    pub(super) fn use_of(&self, callee: &TypedExpr, position: usize) -> ArgumentUse {
        if self.borrowing_parameter(callee, position).is_some() {
            return ArgumentUse::Lent;
        }
        self.templates
            .read_template(callee, ArgumentUse::Taken, |parsed, _| {
                ArgumentUses::of(parsed, position).strongest()
            })
    }

    pub(super) fn borrowing_parameter(
        &self,
        callee: &TypedExpr,
        position: usize,
    ) -> Option<BindingId> {
        let TypedExprKind::Leaf(TypedLeaf::Local(closure)) = &callee.kind else {
            return None;
        };
        let parameter = self.parameters.get(closure)?.get(position)?;
        let borrowed = self.borrowed_parameters.get(closure)?;
        borrowed.get(parameter).copied()
    }
}
