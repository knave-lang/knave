use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::BindingId;
use crate::ownership::functions::{FunctionTable, ParamMode};
use crate::types::{CopyRules, TypedControl, TypedExpr, TypedExprKind};

pub(super) struct CopyBinders<'c> {
    copy: &'c CopyRules<'c>,
    binders: FxHashSet<BindingId>,
}

impl<'c> CopyBinders<'c> {
    pub(super) fn of(
        functions: &FunctionTable,
        modes: &FxHashMap<BindingId, ParamMode>,
        copy: &'c CopyRules<'c>,
    ) -> FxHashSet<BindingId> {
        let mut found = Self {
            copy,
            binders: FxHashSet::default(),
        };
        for function in functions.definitions() {
            let changed = (function.params.iter())
                .filter(|slot| modes.get(&slot.binding) == Some(&ParamMode::Mut));
            let copied = changed.filter(|slot| copy.is_copy(&slot.ty));
            found.binders.extend(copied.map(|slot| slot.binding));
            for expr in function.lambda.body.expressions() {
                found.collect(expr);
            }
        }
        found.binders
    }

    fn collect(&mut self, expr: &TypedExpr) {
        if let TypedExprKind::Control(TypedControl::Match(matched)) = &expr.kind {
            let binders = matched.arms.iter().flat_map(|arm| arm.pattern.binders());
            let copied = binders.filter(|binder| self.copy.is_copy(&binder.ty));
            self.binders.extend(copied.map(|binder| binder.binding));
        }
        for child in expr.children() {
            self.collect(child);
        }
    }
}
