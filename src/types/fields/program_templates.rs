use crate::core::{ModuleId, UnnamedValues};
use crate::modules::ModuleSources;
use crate::types::clause_choice::ClauseChoice;
use crate::types::passing::PassedCall;
use crate::types::ty::Type;
use crate::types::typed::{TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct ProgramTemplates<'p> {
    program: &'p TypedProgram,
    clauses: ClauseChoice<'p>,
}

impl<'p> ProgramTemplates<'p> {
    pub(super) fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            clauses: ClauseChoice::new(program),
        }
    }

    pub(super) fn make_an_unnamed_value(&self, expr: &TypedExpr) -> bool {
        Self::template_run_by(expr).is_some_and(|template| {
            self.is_written_by_the_program(template)
                && (self.clauses).read_selected_template(
                    template,
                    false,
                    UnnamedValues::may_be_made_by,
                )
        })
    }

    fn template_run_by(expr: &TypedExpr) -> Option<&TypedExpr> {
        match PassedCall::of(expr) {
            Some(call) => Some(call.callee),
            None => (!matches!(expr.ty, Type::Function(..))).then_some(expr),
        }
    }

    fn is_written_by_the_program(&self, template: &TypedExpr) -> bool {
        match &template.kind {
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                let kind = self.program.bindings.get(*binding).kind();
                (kind.defining_module()).is_some_and(|module| !self.is_a_prelude_module(module))
            }
            TypedExprKind::Leaf(TypedLeaf::Rust(_)) => {
                (self.program.macros).is_template_of_the_program(template.span)
            }
            _ => false,
        }
    }

    pub(super) fn is_a_prelude_module(&self, id: ModuleId) -> bool {
        (self.program.modules.iter())
            .any(|module| module.id == id && ModuleSources::is_prelude(&module.path))
    }
}
