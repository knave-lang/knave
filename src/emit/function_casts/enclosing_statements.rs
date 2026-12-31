use super::bound_arguments::BoundArguments;
use crate::emit::plan::EmitPlan;
use crate::emit::temporary_search::TemporarySearch;
use crate::types::{PassedCall, TypedExpr, TypedProgram};

pub(super) struct EnclosingStatements<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    bound_arguments: BoundArguments<'a>,
    statements: Vec<EnclosingStatement<'a>>,
}

#[derive(Clone, Copy)]
pub(super) enum EnclosingStatement<'a> {
    Binding(&'a TypedExpr),
    Expression(&'a TypedExpr),
    Argument(PassedCall<'a>, usize),
}

impl<'a> EnclosingStatement<'a> {
    pub(super) fn value(self) -> &'a TypedExpr {
        match self {
            Self::Binding(value) | Self::Expression(value) => value,
            Self::Argument(call, position) => &call.arguments[position].value,
        }
    }
}

impl<'a> EnclosingStatements<'a> {
    pub(super) fn new(
        program: &'a TypedProgram,
        plan: &'a EmitPlan<'a>,
        definition: &'a TypedExpr,
    ) -> Self {
        Self {
            program,
            plan,
            bound_arguments: BoundArguments::new(program, plan, definition),
            statements: Vec::new(),
        }
    }

    pub(super) fn enter(&mut self, statement: EnclosingStatement<'a>) {
        self.statements.push(statement);
    }

    pub(super) fn leave(&mut self) {
        self.statements.pop();
    }

    pub(super) fn lift(&self, temporary: &TypedExpr) -> bool {
        (self.statements.iter()).any(|statement| self.lifts_in(*statement, temporary))
    }

    fn lifts_in(&self, statement: EnclosingStatement<'a>, temporary: &TypedExpr) -> bool {
        let search = TemporarySearch::new(self.program, self.plan);
        let value = statement.value();
        match statement {
            EnclosingStatement::Binding(_) => search.bound_lifts(value).contain(temporary),
            EnclosingStatement::Expression(_) => search.statement_lifts(value).contain(temporary),
            EnclosingStatement::Argument(call, position) => {
                self.bound_arguments.contain(call, position)
                    && search.bound_lifts(value).contain(temporary)
            }
        }
    }
}
