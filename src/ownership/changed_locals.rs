use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::types::{ChangedRoot, PassedCall, TypedExpr};

pub struct ChangedLocals {
    changed: FxHashSet<BindingId>,
}

impl ChangedLocals {
    pub fn in_value(value: &TypedExpr) -> Self {
        let mut locals = Self::none();
        locals.collect(value);
        locals
    }

    pub fn none() -> Self {
        Self {
            changed: FxHashSet::default(),
        }
    }

    pub fn contains(&self, binding: BindingId) -> bool {
        self.changed.contains(&binding)
    }

    fn collect(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            _ if let Some(call) = PassedCall::of(expr) => self.collect_passed(&call),
            _ => self.changed.extend(ChangedRoot::of_borrow(expr)),
        }
        for child in expr.children() {
            self.collect(child);
        }
    }

    fn collect_passed(&mut self, PassedCall { callee, arguments }: &PassedCall) {
        let parameters = callee.ty.parameters().unwrap_or_default();
        let changed = arguments
            .iter()
            .enumerate()
            .filter_map(|(position, argument)| {
                ChangedRoot::of_argument_to(argument, parameters.get(position))
            });
        self.changed.extend(changed);
    }
}
