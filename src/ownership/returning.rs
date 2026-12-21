use super::later_change_reads::LaterChangeReads;
use crate::source::Span;
use crate::types::{TypedExpr, TypedExprKind, TypedLambda, TypedProgram};

pub enum Returning<'p> {
    Function(&'p TypedLambda),
    Closure(&'p TypedLambda),
}

impl<'p> Returning<'p> {
    pub fn all_in(program: &'p TypedProgram) -> Vec<Self> {
        let mut lambdas = Vec::new();
        for definition in program
            .modules
            .iter()
            .flat_map(|module| &module.definitions)
        {
            if let TypedExprKind::Fn(function) = &definition.value.kind {
                lambdas.push(Self::Function(function));
            }
            for child in definition.value.children() {
                Self::collect_closures(child, &mut lambdas);
            }
        }
        lambdas
    }

    fn collect_closures(expr: &'p TypedExpr, lambdas: &mut Vec<Self>) {
        if let TypedExprKind::Fn(closure) = &expr.kind {
            lambdas.push(Self::Closure(closure));
        }
        for child in expr.children() {
            Self::collect_closures(child, lambdas);
        }
    }

    pub fn lambda(&self) -> &'p TypedLambda {
        match self {
            Self::Function(lambda) | Self::Closure(lambda) => lambda,
        }
    }

    pub fn reads_a_change_of(&self, closure: &TypedLambda, made: Span) -> bool {
        match self {
            // TODO rm-081d: report a function's read of a local that its returned closure changes.
            Self::Function(_) => false,
            Self::Closure(lambda) => LaterChangeReads::of(lambda).reads_a_change_of(closure, made),
        }
    }
}
