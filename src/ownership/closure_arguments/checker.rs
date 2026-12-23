use super::body_entry::BodyEntry;
use super::certain_ties::CertainTies;
use super::closure_results::ClosureResults;
use super::enclosing_bodies::EnclosingBodies;
use super::iterated_items::IteratedItems;
use super::lasting_parameters::LastingParameters;
use super::let_values::LetValues;
use super::origin_search::OriginSearch;
use super::problems::ClosureArgumentProblems;
use super::surely_kept_borrows::SurelyKeptBorrows;
use super::tying_functions::TyingFunctions;
use crate::diagnostic::Diagnostic;
use crate::modules::ModuleSources;
use crate::ownership::loans::{CertainHoldings, WalkRules};
use crate::types::{
    DefinitionTable, PassedCall, Pipelines, TypedDefinition, TypedExpr, TypedExprKind, TypedProgram,
};

pub struct ClosureArguments<'p> {
    program: &'p TypedProgram,
    definitions: &'p DefinitionTable<'p>,
}

struct DefinitionCheck<'c> {
    definition: &'c TypedDefinition,
    program: &'c TypedProgram,
    items: IteratedItems<'c>,
    lets: &'c LetValues<'c>,
    tying: TyingFunctions<'c>,
    results: &'c ClosureResults<'c>,
    lasting: &'c LastingParameters<'c>,
    bodies: EnclosingBodies<'c>,
    diagnostics: Vec<Diagnostic>,
}

impl<'p> ClosureArguments<'p> {
    pub fn of(program: &'p TypedProgram, definitions: &'p DefinitionTable<'p>) -> Self {
        Self {
            program,
            definitions,
        }
    }

    pub fn check(&self) -> Vec<Diagnostic> {
        if !TyingFunctions::exist_in(self.program) {
            return Vec::new();
        }
        let lets = LetValues::of(self.program);
        let items = IteratedItems::new(Pipelines::new(
            self.program.declarations.types().rust_types(),
        ));
        let ties = CertainTies::new(self.program, items, &lets);
        let kept = SurelyKeptBorrows::new(self.program, self.definitions);
        let rules = WalkRules::holding(
            self.program,
            CertainHoldings::new(self.program, &ties, &kept),
        );
        let results = ClosureResults::new(&rules, &ties, &lets);
        let lasting = LastingParameters::new(self.program, self.definitions, &lets);
        self.user_definitions()
            .flat_map(|definition| {
                DefinitionCheck {
                    definition,
                    program: self.program,
                    items,
                    lets: &lets,
                    tying: TyingFunctions::new(self.program, self.definitions, &lets),
                    results: &results,
                    lasting: &lasting,
                    bodies: EnclosingBodies::new(self.program, &rules),
                    diagnostics: Vec::new(),
                }
                .diagnostics()
            })
            .collect()
    }

    fn user_definitions(&self) -> impl Iterator<Item = &'p TypedDefinition> + '_ {
        self.program
            .modules
            .iter()
            .filter(|module| !ModuleSources::is_prelude(&module.path))
            .flat_map(|module| &module.definitions)
    }
}

impl<'c> DefinitionCheck<'c> {
    fn diagnostics(mut self) -> Vec<Diagnostic> {
        self.body(&self.definition.value, BodyEntry::ParameterIsTheSource);
        self.diagnostics
    }

    fn expr(&mut self, expr: &'c TypedExpr) {
        if let TypedExprKind::Fn(lambda) = &expr.kind {
            let entry = if self.lets.names(lambda) {
                BodyEntry::ParameterIsTheSource
            } else {
                BodyEntry::SourceIsUnknown
            };
            self.body(expr, entry);
        } else if let Some(call) = PassedCall::of(expr) {
            self.call(call);
        } else {
            self.children(expr);
        }
    }

    fn body(&mut self, expr: &'c TypedExpr, entry: BodyEntry<'c>) {
        match &expr.kind {
            TypedExprKind::Fn(lambda) => {
                self.bodies.enter(lambda, entry);
                self.children(expr);
                self.bodies.leave();
            }
            _ => self.expr(expr),
        }
    }

    fn children(&mut self, expr: &'c TypedExpr) {
        for child in expr.children() {
            self.expr(child);
        }
    }

    fn call(&mut self, call: PassedCall<'c>) {
        let problems: Vec<Diagnostic> = (call.arguments.iter().enumerate())
            .filter_map(|(position, argument)| self.problem(call.callee, position, &argument.value))
            .collect();
        self.diagnostics.extend(problems);
        self.body(call.callee, BodyEntry::Loop);
        for (position, argument) in call.arguments.iter().enumerate() {
            self.argument(call, position, &argument.value);
        }
    }

    fn argument(&mut self, call: PassedCall<'c>, position: usize, value: &'c TypedExpr) {
        match &value.kind {
            TypedExprKind::Fn(_) if self.tying.lends_briefly(call.callee, position) => {
                self.body(value, BodyEntry::ParameterIsTheSource);
            }
            TypedExprKind::Fn(lambda)
                if lambda.params.len() == 1 && self.passes_only_items(call, position) =>
            {
                self.body(value, BodyEntry::Passed(call, position));
            }
            _ => self.expr(value),
        }
    }

    fn passes_only_items(&self, call: PassedCall<'c>, closure: usize) -> bool {
        match (call.arguments, closure) {
            ([_, source], 0) | ([source, _], 1) => {
                self.items.borrow_from_the_source(&source.value.ty)
            }
            _ => false,
        }
    }

    fn problem(
        &self,
        callee: &TypedExpr,
        position: usize,
        closure: &'c TypedExpr,
    ) -> Option<Diagnostic> {
        let tie = self.tying.tie(callee, position)?;
        let lasting = self.lasting.for_tie(self.definition, tie.lifetime);
        let short =
            OriginSearch::new(&self.bodies, self.results, lasting).first_short_of(closure)?;
        let called = self.program.bindings.get(tie.function).name();
        Some(ClosureArgumentProblems::new(called, &tie).short_borrow(closure.span, &short))
    }
}
