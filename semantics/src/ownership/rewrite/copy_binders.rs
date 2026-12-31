use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::functions::{FunctionInfo, FunctionTable};
use crate::types::{CopyRules, TypedControl, TypedExpr, TypedExprKind, TypedMatch};

pub(super) struct CopyBinders<'f> {
    copy: &'f CopyRules<'f>,
    every: FxHashSet<BindingId>,
    whole: FxHashSet<BindingId>,
    functions_with_a_whole_one: Vec<&'f FunctionInfo>,
}

impl<'f> CopyBinders<'f> {
    pub(super) fn of(functions: &'f FunctionTable, copy: &'f CopyRules<'f>) -> Self {
        let mut binders = Self {
            copy,
            every: FxHashSet::default(),
            whole: FxHashSet::default(),
            functions_with_a_whole_one: Vec::new(),
        };
        for function in functions.definitions() {
            binders.collect_from(function);
        }
        binders
    }

    pub(super) fn bind_whole(&self, binder: BindingId) -> bool {
        self.whole.contains(&binder)
    }

    pub(super) fn functions_with_a_whole_one(&self) -> &[&'f FunctionInfo] {
        &self.functions_with_a_whole_one
    }

    pub(super) fn into_every(self) -> FxHashSet<BindingId> {
        self.every
    }

    fn collect_from(&mut self, function: &'f FunctionInfo) {
        let known = self.whole.len();
        for expr in function.lambda.body.expressions() {
            self.collect(expr);
        }
        if self.whole.len() > known {
            self.functions_with_a_whole_one.push(function);
        }
    }

    fn collect(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind {
            self.collect_arms(matched);
        }
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn collect_arms(&mut self, matched: &TypedMatch) {
        for arm in &matched.arms {
            for binder in arm.pattern.binders() {
                if self.copy.is_copy(&binder.ty) {
                    self.every.insert(binder.binding);
                }
            }
            if let Some(whole) = arm.pattern.name()
                && self.every.contains(&whole.binding)
            {
                self.whole.insert(whole.binding);
            }
        }
    }
}
