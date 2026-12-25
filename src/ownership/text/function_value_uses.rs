use rustc_hash::FxHashSet;

use super::text_program::TextProgram;
use crate::core::BindingId;
use crate::types::{TypedArgument, TypedExpr, TypedExprKind, TypedLeaf};

pub struct FunctionValueUses<'u, 'p> {
    program: &'u TextProgram<'p>,
    used: FxHashSet<BindingId>,
}

impl<'u, 'p> FunctionValueUses<'u, 'p> {
    pub fn in_program(program: &'u TextProgram<'p>) -> FxHashSet<BindingId> {
        let mut uses = Self {
            program,
            used: FxHashSet::default(),
        };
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
            TypedExprKind::Call(callee, arguments) => {
                if let TypedExprKind::Leaf(TypedLeaf::Global(function, _)) = callee.kind {
                    self.arguments_of(function, arguments);
                } else {
                    self.value(expr);
                }
            }
            _ => self.value(expr),
        }
    }

    fn arguments_of(&mut self, function: BindingId, arguments: &[TypedArgument]) {
        for (position, argument) in arguments.iter().enumerate() {
            let wrapped = argument.value.function_value().is_some()
                && self.takes_a_function_at(function, position);
            if !wrapped {
                self.expr(&argument.value);
            }
        }
    }

    fn takes_a_function_at(&self, function: BindingId, position: usize) -> bool {
        let parameter =
            (self.program.definition(function)).and_then(|definition| {
                match &definition.value.kind {
                    TypedExprKind::Fn(lambda) => lambda.params.get(position),
                    _ => None,
                }
            });
        parameter.is_some_and(|parameter| parameter.ty.holds_function())
    }

    fn value(&mut self, expr: &TypedExpr) {
        if let Some((function, _)) = expr.function_value() {
            self.used.insert(function);
        }
        for child in expr.children() {
            self.expr(child);
        }
    }
}
