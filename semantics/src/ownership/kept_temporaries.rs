use super::bound_locals::BoundLocals;
use super::call_result_sources::CallResultSources;
use super::kept_call::KeptCall;
use super::kept_temporary_problems::{KeptBorrow, KeptTemporary, KeptTemporaryProblems};
use super::kept_values::{KeptByArgument, KeptValueReports, KeptValues};
use super::lent_temporaries::{LentTemporary, LentValue};
use super::program_tables::ProgramTables;
use super::result_scope::ResultScope;
use super::returned::LocalBorrowsInRun;
use crate::diagnostic::Diagnostic;
use crate::types::owners::BuiltParts;
use crate::types::{
    CalledFunction, DefinitionTable, ProgramDefinitions, Regions, ResultRegions, ReturnedFrom,
    ReturnedValues, TypedArgument, TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr,
    TypedExprKind, TypedLambda, TypedMatch, TypedProgram,
};

pub struct KeptTemporaries<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    regions: &'p Regions,
    parts: &'p BuiltParts<'p>,
    temporaries: LentTemporary<'p>,
    kept_values: KeptValues<'p>,
}

struct OutlivingCall<'o, 'p> {
    call: &'p TypedExpr,
    called: CalledFunction<'p, 'p>,
    scope: ResultScope<'o, 'p>,
    outliving: &'p TypedExpr,
}

impl<'p> KeptTemporaries<'p> {
    pub fn new(tables: ProgramTables<'p>) -> Self {
        let program = tables.program;
        Self {
            program,
            definitions: tables.definitions,
            parts: tables.parts,
            regions: &program.ownership.regions,
            temporaries: LentTemporary::new(program, CallResultSources::new(program), tables.parts),
            kept_values: KeptValues::default(),
        }
    }

    pub fn check_beside(mut self, local_borrows: LocalBorrowsInRun<'p>) -> KeptValueReports {
        for definition in ProgramDefinitions::new(self.program).judged_of_user() {
            self.definition(&definition.value);
        }
        self.kept_values.reports_beside(local_borrows, self.program)
    }

    fn definition(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(function) => self
                .returned_tail_before_its_statements(function, |locals| {
                    ResultScope::ReturnedByFunction(function, locals)
                }),
            _ => self.walk(value),
        }
    }

    fn walk(&mut self, expr: &'p TypedExpr) {
        match &expr.kind {
            TypedExprKind::Call(callee, arguments)
                if let TypedExprKind::Fn(body) = &callee.kind =>
            {
                self.bound_arguments(arguments);
                self.block(&body.body);
            }
            TypedExprKind::Recur(arguments) => self.bound_arguments(arguments),
            TypedExprKind::Fn(closure) => self
                .returned_tail_before_its_statements(closure, |locals| {
                    ResultScope::ReturnedByClosure(closure, locals)
                }),
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => expr
                .children()
                .into_iter()
                .for_each(|child| self.walk(child)),
        }
    }

    fn returned_tail_before_its_statements(
        &mut self,
        lambda: &'p TypedLambda,
        scope_of: impl for<'o> FnOnce(&'o BoundLocals<'o, 'p, 'p>) -> ResultScope<'o, 'p>,
    ) {
        let kept = self.returned_tail(lambda, scope_of);
        self.kept_values.extend(kept);
        self.block(&lambda.body);
    }

    fn returned_tail(
        &self,
        lambda: &'p TypedLambda,
        scope_of: impl for<'o> FnOnce(&'o BoundLocals<'o, 'p, 'p>) -> ResultScope<'o, 'p>,
    ) -> Vec<KeptByArgument<'p>> {
        let Some(tail) = lambda.body.tail() else {
            return Vec::new();
        };
        let locals = self.temporaries.function_locals(&lambda.body);
        self.kept_calls(ReturnedFrom::Body(&lambda.body), tail, scope_of(&locals))
    }

    fn matched(&mut self, matched: &'p TypedMatch) {
        self.walk(&matched.value);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn bound_arguments(&mut self, arguments: &'p [TypedArgument]) {
        for argument in arguments {
            let kept = self.outliving(&argument.value, ResultScope::Statement);
            self.kept_values.extend(kept);
            self.walk(&argument.value);
        }
    }

    fn block(&mut self, block: &'p TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(_, value) => {
                    let kept = self.outliving(value, ResultScope::Statement);
                    self.kept_values.extend(kept);
                    self.walk(value);
                }
                TypedBodyItem::Expr(expr) => self.walk(expr),
            }
        }
    }

    fn outliving(
        &self,
        value: &'p TypedExpr,
        scope: ResultScope<'_, 'p>,
    ) -> Vec<KeptByArgument<'p>> {
        self.kept_calls(ReturnedFrom::Value(value), value, scope)
    }

    fn kept_calls(
        &self,
        returned: ReturnedFrom<'p>,
        outliving: &'p TypedExpr,
        scope: ResultScope<'_, 'p>,
    ) -> Vec<KeptByArgument<'p>> {
        ReturnedValues::new(self.program)
            .through_locals_and_parts(returned, |reached| self.parts.parts(reached))
            .into_iter()
            .filter_map(|call| Some((call, self.definitions.called_function(call)?)))
            .flat_map(|(call, called)| {
                self.kept_call(&OutlivingCall {
                    call,
                    called,
                    scope,
                    outliving,
                })
            })
            .collect()
    }

    fn kept_call(&self, call: &OutlivingCall<'_, 'p>) -> Vec<KeptByArgument<'p>> {
        let lambda = call.called.lambda;
        if !lambda.returns_closure() {
            return Vec::new();
        }
        let kept = ResultRegions::of(self.regions, lambda).kept();
        lambda
            .params
            .iter()
            .zip(call.called.arguments)
            .filter(|(parameter, _)| kept.contains(&parameter.binding))
            .filter_map(|(parameter, argument)| {
                let lent = self.lent(call, parameter, argument)?;
                let diagnostic = self.diagnostic(call, parameter, &lent);
                Some(KeptByArgument::new(
                    &argument.value,
                    lent.reached,
                    diagnostic,
                ))
            })
            .collect()
    }

    fn lent(
        &self,
        call: &OutlivingCall<'_, 'p>,
        parameter: &TypedBinder,
        argument: &'p TypedArgument,
    ) -> Option<LentValue<'p>> {
        let kept_call = KeptCall {
            call: call.call,
            argument,
            outliving: call.outliving,
        };
        let scope = self.temporaries.argument_scope(kept_call, call.scope);
        self.temporaries
            .lent_in(parameter, &scope, call.scope)
            .or_else(|| {
                self.temporaries
                    .lent_from_function(parameter, &scope, call.scope)
            })
    }

    fn diagnostic(
        &self,
        call: &OutlivingCall,
        parameter: &TypedBinder,
        lent: &LentValue<'p>,
    ) -> Diagnostic {
        let bindings = &self.program.bindings;
        KeptTemporaryProblems::kept_temporary(&KeptTemporary {
            argument: lent.labeled.span,
            callee: bindings.get(call.called.function).name(),
            parameter: bindings.get(parameter.binding).name(),
            parameter_span: parameter.span,
            kept_borrow: KeptBorrow::of(&parameter.ty),
            kept_until: call.scope.kept_until(),
            kept_kind: &lent.kind,
        })
    }
}
