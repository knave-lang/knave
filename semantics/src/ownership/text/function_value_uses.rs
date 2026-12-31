use rustc_hash::FxHashSet;

use super::text_program::TextProgram;
use crate::core::BindingId;
use crate::types::{TypedExpr, TypedExprKind, TypedStructExpr};

#[derive(Default)]
pub struct FunctionValueUses {
    unwrapped: FxHashSet<BindingId>,
}

impl FunctionValueUses {
    pub fn unwrapped_in(program: &TextProgram<'_>) -> FxHashSet<BindingId> {
        let mut uses = Self::default();
        (program.definitions().written_modules())
            .flat_map(|module| &module.definitions)
            .for_each(|definition| uses.value(&definition.value));
        uses.unwrapped
    }

    fn value(&mut self, expr: &TypedExpr) {
        if let Some(named) = expr.function_value() {
            self.unwrapped.insert(named.binding);
        }
        self.parts(expr);
    }

    fn parts(&mut self, expr: &TypedExpr) {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments) => {
                self.parts(callee);
                self.wrapped(arguments.iter().map(|argument| &argument.value));
            }
            TypedExprKind::Struct(TypedStructExpr::New(_, fields)) => {
                self.wrapped(fields.iter().map(|(_, value)| value));
            }
            _ => (expr.children().into_iter()).for_each(|child| self.value(child)),
        }
    }

    fn wrapped<'e>(&mut self, values: impl Iterator<Item = &'e TypedExpr>) {
        for value in values {
            self.parts(value);
        }
    }
}
