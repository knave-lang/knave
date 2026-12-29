use rustc_hash::FxHashSet;

use crate::core::BindingId;
use crate::ownership::subtree::Subtree;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub struct FunctionValueNames {
    named: FxHashSet<BindingId>,
}

impl FunctionValueNames {
    pub fn of(program: &TypedProgram) -> Self {
        let expressions: Vec<&TypedExpr> = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Subtree::of(&definition.value))
            .collect();
        let direct_callees: FxHashSet<*const TypedExpr> = (expressions.iter())
            .filter_map(|expr| PassedCall::of(expr))
            .map(|call| std::ptr::from_ref(call.callee))
            .collect();
        let named = (expressions.into_iter())
            .filter(|expr| !direct_callees.contains(&std::ptr::from_ref(*expr)))
            .filter_map(TypedExpr::function_value)
            .map(|function| function.binding)
            .collect();
        Self { named }
    }

    pub fn include(&self, function: BindingId) -> bool {
        self.named.contains(&function)
    }
}
