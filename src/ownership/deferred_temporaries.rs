use super::kept_temporary_problems::{DeferredTemporary, KeptTemporaryProblems};
use crate::core::DeferredPlaceholders;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::types::owners::LendingExpression;
use crate::types::{PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub struct DeferredTemporaries<'p> {
    program: &'p TypedProgram,
    problems: Vec<Diagnostic>,
}

impl<'p> DeferredTemporaries<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            problems: Vec::new(),
        }
    }

    pub fn check(mut self) -> Vec<Diagnostic> {
        let user_definitions = self
            .program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions);
        for definition in user_definitions {
            self.walk(&definition.value);
        }
        self.problems
    }

    fn walk(&mut self, expr: &'p TypedExpr) {
        if let Some(PassedCall { callee, arguments }) = PassedCall::of(expr) {
            let positions = self.tied_deferred_positions(callee);
            if !positions.is_empty() && self.program.type_holds_borrow(&expr.ty) {
                for position in positions {
                    self.check_argument(callee, arguments.get(position));
                }
            }
        }
        for child in expr.children() {
            self.walk(child);
        }
    }

    fn tied_deferred_positions(&self, callee: &TypedExpr) -> Vec<usize> {
        self.program
            .template_borrows
            .read_template(callee, Vec::new(), |parsed, ties| {
                DeferredPlaceholders::of(parsed.pieces())
                    .into_iter()
                    .filter(|position| ties.and_then(|ties| ties.tie_at(*position)).is_some())
                    .collect()
            })
    }

    fn check_argument(&mut self, callee: &TypedExpr, argument: Option<&TypedArgument>) {
        if let Some(argument) = argument
            && LendingExpression::argument_lends_a_temporary(argument)
        {
            self.report(callee, argument);
        }
    }

    fn report(&mut self, callee: &TypedExpr, argument: &TypedArgument) {
        self.problems
            .push(KeptTemporaryProblems::deferred_temporary(
                &DeferredTemporary {
                    argument: argument.value.span,
                    callee: self.callee_name(callee),
                },
            ));
    }

    fn callee_name(&self, callee: &TypedExpr) -> Option<&'p str> {
        match callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding)) => {
                Some(self.program.bindings.get(binding).name())
            }
            _ => None,
        }
    }
}
