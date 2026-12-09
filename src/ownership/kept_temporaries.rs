use rustc_hash::FxHashSet;

use super::call_result_sources::CallResultSources;
use super::kept_temporary_problems::{KeptBorrow, KeptTemporary, KeptTemporaryProblems};
use super::lent_temporary::{KeptCall, LentTemporary, LentValue};
use super::result_scope::ResultScope;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::source::Span;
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
    temporaries: LentTemporary<'p>,
    reported_kept_values: FxHashSet<Span>,
    problems: Vec<Diagnostic>,
}

struct KeptReport {
    kept_value: Span,
    diagnostic: Diagnostic,
}

struct OutlivingCall<'o, 'p> {
    called: CalledFunction<'p, 'p>,
    scope: ResultScope<'o, 'p>,
    outliving: &'p TypedExpr,
}

#[derive(Clone, Copy)]
enum Returner {
    Function,
    Closure,
}

impl<'p> KeptTemporaries<'p> {
    pub fn new(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
            regions: &program.ownership.regions,
            temporaries: LentTemporary::new(
                program,
                CallResultSources::new(program),
                BuiltParts::new(program, definitions),
            ),
            reported_kept_values: FxHashSet::default(),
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
            self.definition(&definition.value);
        }
        self.problems
    }

    fn definition(&mut self, value: &'p TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(function) => {
                self.returned_tail_before_its_statements(function, Returner::Function)
            }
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
            TypedExprKind::Fn(closure) => {
                self.returned_tail_before_its_statements(closure, Returner::Closure)
            }
            TypedExprKind::Control(TypedControl::Block(block)) => self.block(block),
            TypedExprKind::Control(TypedControl::Match(matched)) => self.matched(matched),
            _ => expr
                .children()
                .into_iter()
                .for_each(|child| self.walk(child)),
        }
    }

    fn returned_tail_before_its_statements(&mut self, lambda: &'p TypedLambda, returner: Returner) {
        let problems = self.returned_tail(lambda, returner);
        self.report_once(problems);
        self.block(&lambda.body);
    }

    fn returned_tail(&self, lambda: &'p TypedLambda, returner: Returner) -> Vec<KeptReport> {
        let Some(tail) = lambda.body.tail() else {
            return Vec::new();
        };
        let locals = self.temporaries.function_locals(&lambda.body);
        let scope = match returner {
            Returner::Function => ResultScope::ReturnedByFunction(lambda, &locals),
            Returner::Closure => ResultScope::ReturnedByClosure(&locals),
        };
        self.outliving(tail, scope)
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

    fn report_once(&mut self, reports: Vec<KeptReport>) {
        for report in reports {
            let reported_from_an_outer_value = !self.reported_kept_values.insert(report.kept_value);
            if !reported_from_an_outer_value {
                self.problems.push(report.diagnostic);
            }
        }
    }

    fn outliving(&self, value: &'p TypedExpr, scope: ResultScope<'_, 'p>) -> Vec<KeptReport> {
        ReturnedValues::new(self.program)
            .through_locals(value)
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

    fn kept_call(&self, call: &OutlivingCall<'_, 'p>) -> Vec<KeptReport> {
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
                Some(self.report(call, parameter, lent))
            })
            .collect()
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

    fn report(&self, call: &OutlivingCall, parameter: &TypedBinder, lent: LentValue) -> KeptReport {
        let bindings = &self.program.bindings;
        let diagnostic = KeptTemporaryProblems::kept_temporary(&KeptTemporary {
            argument: lent.labeled.span,
            callee: bindings.get(call.called.function).name(),
            parameter: bindings.get(parameter.binding).name(),
            parameter_span: parameter.span,
            kept_borrow: KeptBorrow::of(&parameter.ty),
            kept_until: call.scope.kept_until(),
            kept_value: lent.kind,
        });
        KeptReport {
            kept_value: lent.kept.span,
            diagnostic,
        }
    }
}
