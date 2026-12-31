use crate::emit::plan::EmitPlan;
use crate::emit::temporary_search::TemporarySearch;
use crate::types::{TypedExpr, TypedProgram};

pub(super) struct EnclosingStatements<'a> {
    program: &'a TypedProgram,
    plan: &'a EmitPlan<'a>,
    statements: Vec<EnclosingStatement<'a>>,
}

#[derive(Clone, Copy)]
pub(super) enum EnclosingStatement<'a> {
    Binding(&'a TypedExpr),
    Expression(&'a TypedExpr),
}

impl<'a> EnclosingStatement<'a> {
    pub(super) fn value(self) -> &'a TypedExpr {
        match self {
            Self::Binding(value) | Self::Expression(value) => value,
        }
    }
}

impl<'a> EnclosingStatements<'a> {
    pub(super) fn new(program: &'a TypedProgram, plan: &'a EmitPlan<'a>) -> Self {
        Self {
            program,
            plan,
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
        self.statements.iter().any(|statement| {
            let search = TemporarySearch::new(self.program, self.plan);
            let lifts = match statement {
                EnclosingStatement::Binding(value) => search.bound_lifts(value),
                EnclosingStatement::Expression(value) => search.statement_lifts(value),
            };
            lifts.contain(temporary)
        })
    }
}
