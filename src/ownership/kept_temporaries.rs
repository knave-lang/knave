use rustc_hash::FxHashSet;

use super::bound_locals::BoundLocals;
use super::call_result_sources::CallResultSources;
use super::definition_refusals::DefinitionRefusals;
use super::kept_call::KeptCall;
use super::kept_temporary_problems::{KeptBorrow, KeptTemporary, KeptTemporaryProblems};
use super::lent_temporary::{LentTemporary, LentValue};
use super::loans::LabeledSpans;
use super::program_tables::ProgramTables;
use super::result_scope::ResultScope;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::types::owners::BuiltParts;
use crate::types::{
    CalledFunction, DefinitionTable, Regions, ResultRegions, ReturnedValues, TypedArgument,
    TypedBinder, TypedBlock, TypedBodyItem, TypedControl, TypedExpr, TypedExprKind, TypedLambda,
    TypedMatch, TypedProgram,
};

pub struct KeptTemporaries<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
    regions: &'p Regions,
    parts: &'p BuiltParts<'p>,
    temporaries: LentTemporary<'p>,
    local_borrows: &'p LabeledSpans,
    reported_kept_values: FxHashSet<*const TypedExpr>,
    problems: Vec<Diagnostic>,
}

struct KeptReport<'p> {
    kept: &'p TypedExpr,
    diagnostic: Diagnostic,
}

struct OutlivingCall<'o, 'p> {
    called: CalledFunction<'p, 'p>,
    scope: ResultScope<'o, 'p>,
    outliving: &'p TypedExpr,
}

impl<'p> KeptTemporaries<'p> {
    pub fn new(tables: ProgramTables<'p>, local_borrows: &'p LabeledSpans) -> Self {
        let program = tables.program;
        Self {
            program,
            definitions: tables.definitions,
            parts: tables.parts,
            regions: &program.ownership.regions,
            temporaries: LentTemporary::new(program, CallResultSources::new(program), tables.parts),
            local_borrows,
            reported_kept_values: FxHashSet::default(),
            problems: Vec::new(),
        }
    }

    pub fn check(mut self) -> Vec<DefinitionRefusals<'p>> {
        let mut refusals = Vec::new();
        let user_definitions = self
            .program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions);
        for definition in user_definitions {
            self.definition(&definition.value);
            if !self.problems.is_empty() {
                refusals.push(DefinitionRefusals {
                    definition,
                    diagnostics: std::mem::take(&mut self.problems),
                });
            }
        }
        refusals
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
        let problems = self.returned_tail(lambda, scope_of);
        self.report_once(problems);
        self.block(&lambda.body);
    }

    fn returned_tail(
        &self,
        lambda: &'p TypedLambda,
        scope_of: impl for<'o> FnOnce(&'o BoundLocals<'o, 'p, 'p>) -> ResultScope<'o, 'p>,
    ) -> Vec<KeptReport<'p>> {
        let Some(tail) = lambda.body.tail() else {
            return Vec::new();
        };
        let locals = self.temporaries.function_locals(&lambda.body);
        self.outliving(tail, scope_of(&locals))
    }

    fn matched(&mut self, matched: &'p TypedMatch) {
        self.walk(&matched.value);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn bound_arguments(&mut self, arguments: &'p [TypedArgument]) {
        for argument in arguments {
            let problems = self.outliving(&argument.value, ResultScope::Statement);
            self.report_once(problems);
            self.walk(&argument.value);
        }
    }

    fn block(&mut self, block: &'p TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(_, value) => {
                    let problems = self.outliving(value, ResultScope::Statement);
                    self.report_once(problems);
                    self.walk(value);
                }
                TypedBodyItem::Expr(expr) => self.walk(expr),
            }
        }
    }

    fn report_once(&mut self, reports: Vec<KeptReport<'p>>) {
        for report in reports {
            let reported_from_an_outer_value = !self
                .reported_kept_values
                .insert(std::ptr::from_ref(report.kept));
            if !reported_from_an_outer_value {
                self.problems.push(report.diagnostic);
            }
        }
    }

    fn outliving(&self, value: &'p TypedExpr, scope: ResultScope<'_, 'p>) -> Vec<KeptReport<'p>> {
        ReturnedValues::new(self.program)
            .through_locals_and_parts(value, |reached| self.parts.parts(reached))
            .into_iter()
            .filter_map(|returned| self.definitions.called_function(returned))
            .flat_map(|called| {
                self.kept_call(&OutlivingCall {
                    called,
                    scope,
                    outliving: value,
                })
            })
            .collect()
    }

    fn kept_call(&self, call: &OutlivingCall<'_, 'p>) -> Vec<KeptReport<'p>> {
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
                let lent = self.lent(call, parameter, &argument.value)?;
                let unreported = !self.reported_as_local_borrow(call, &argument.value);
                unreported.then(|| self.report(call, parameter, lent))
            })
            .collect()
    }

    fn reported_as_local_borrow(&self, call: &OutlivingCall, argument: &TypedExpr) -> bool {
        call.scope
            .owned_values()
            .zip(argument.place_root())
            .and_then(|(owned, root)| owned.of(root))
            .is_some_and(|dropped| self.local_borrows.labels(dropped.span()))
    }

    fn lent(
        &self,
        call: &OutlivingCall<'_, 'p>,
        parameter: &TypedBinder,
        argument: &'p TypedExpr,
    ) -> Option<LentValue<'p>> {
        let kept_call = KeptCall {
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

    fn report(
        &self,
        call: &OutlivingCall,
        parameter: &TypedBinder,
        lent: LentValue<'p>,
    ) -> KeptReport<'p> {
        let bindings = &self.program.bindings;
        let diagnostic = KeptTemporaryProblems::kept_temporary(&KeptTemporary {
            argument: lent.labeled.span,
            callee: bindings.get(call.called.function).name(),
            parameter: bindings.get(parameter.binding).name(),
            parameter_span: parameter.span,
            kept_borrow: KeptBorrow::of(&parameter.ty),
            kept_until: call.scope.kept_until(),
            kept_kind: lent.kind,
        });
        KeptReport {
            kept: lent.kept,
            diagnostic,
        }
    }
}
