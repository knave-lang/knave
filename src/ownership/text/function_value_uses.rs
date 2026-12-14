use rustc_hash::FxHashSet;

use super::text_program::TextProgram;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedLeaf};

#[derive(Default)]
pub struct FunctionValueUses {
    used: FxHashSet<BindingId>,
}

impl FunctionValueUses {
    pub fn in_program(program: &TextProgram<'_>) -> FxHashSet<BindingId> {
        let mut uses = Self::default();
        for definition in program
            .written_modules()
            .flat_map(|module| &module.definitions)
        {
            uses.expr(&definition.value);
        }
        uses.used
    }

    fn expr(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments) if Self::names_a_global(callee) => {
                for argument in arguments {
                    self.expr(&argument.value);
                }
            }
            _ => self.value(expr),
        }
    }

    fn value(&mut self, expr: &TypedExpr) {
        if let Some((function, _)) = expr.function_value() {
            self.used.insert(function);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn names_a_global(callee: &TypedExpr) -> bool {
        matches!(callee.kind, TypedExprKind::Leaf(TypedLeaf::Global(_)))
    }
}
