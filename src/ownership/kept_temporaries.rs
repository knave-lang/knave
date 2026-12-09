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

struct OutlivingCall<'p> {
    called: CalledFunction<'p, 'p>,
    scope: ResultScope<'p>,
    outliving: &'p TypedExpr,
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
            TypedExprKind::Fn(function) => self.returned_tail_before_its_statements(
                function,
                ResultScope::ReturnedByFunction(function),
            ),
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
                self.returned_tail_before_its_statements(closure, ResultScope::ReturnedByClosure)
            }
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
        scope: ResultScope<'p>,
    ) {
        if let Some(tail) = lambda.body.tail() {
            self.outliving(tail, scope);
        }
        self.block(&lambda.body);
    }

    fn matched(&mut self, matched: &'p TypedMatch) {
        self.walk(&matched.value);
        for arm in &matched.arms {
            self.block(&arm.body);
        }
    }

    fn bound_arguments(&mut self, arguments: &'p [TypedArgument]) {
        for argument in arguments {
            self.outliving(&argument.value, ResultScope::Statement);
            self.walk(&argument.value);
        }
    }

    fn block(&mut self, block: &'p TypedBlock) {
        for item in &block.items {
            match item {
                TypedBodyItem::Let(_, value) => {
                    self.outliving(value, ResultScope::Statement);
                    self.walk(value);
                }
                TypedBodyItem::Expr(expr) => self.walk(expr),
            }
        }
    }

    fn outliving(&mut self, value: &'p TypedExpr, scope: ResultScope<'p>) {
        for returned in ReturnedValues::new(self.program).through_locals(value) {
            if let Some(called) = self.definitions.called_function(returned) {
                self.kept_call(OutlivingCall {
                    called,
                    scope,
                    outliving: value,
                });
            }
        }
    }

    fn kept_call(&mut self, call: OutlivingCall<'p>) {
        let lambda = call.called.lambda;
        if !lambda.returns_closure() {
            return;
        }
        let kept = ResultRegions::of(self.regions, lambda).kept();
        for (parameter, argument) in lambda.params.iter().zip(call.called.arguments) {
            if !kept.contains(&parameter.binding) {
                continue;
            }
            let kept_call = KeptCall {
                argument: &argument.value,
                outliving: call.outliving,
                scope: call.scope,
            };
            if let Some(lent) = self.temporaries.lent_in(parameter, kept_call) {
                self.report_once(&call, parameter, lent);
            }
        }
    }

    fn report_once(&mut self, call: &OutlivingCall, parameter: &TypedBinder, lent: LentValue) {
        let reported_from_an_outer_value = !self.reported_kept_values.insert(lent.value.span);
        if reported_from_an_outer_value {
            return;
        }
        let bindings = &self.program.bindings;
        self.problems
            .push(KeptTemporaryProblems::kept_temporary(&KeptTemporary {
                argument: lent.value.span,
                callee: bindings.get(call.called.function).name(),
                parameter: bindings.get(parameter.binding).name(),
                parameter_span: parameter.span,
                kept_borrow: KeptBorrow::of(&parameter.ty),
                kept_until: call.scope.kept_until(),
                kept_value: lent.kind,
            }));
    }
}
