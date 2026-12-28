use std::cell::OnceCell;

use rustc_hash::FxHashMap;

use super::kept_temporary_problems::{DeferredTemporary, KeptTemporaryProblems};
use crate::core::{DeferredArguments, RustTemplate};
use crate::diagnostic::{Diagnostic, Diagnostics};
use crate::types::owners::TiedLoans;
use crate::types::{
    DefinitionTable, PassedCall, ProgramDefinitions, TypedArgument, TypedExpr, TypedExprKind,
    TypedLeaf, TypedProgram,
};

pub struct DeferredTemporaries<'p> {
    program: &'p TypedProgram,
    definitions: OnceCell<DefinitionTable<'p>>,
    deferred: FxHashMap<*const RustTemplate, DeferredArguments>,
    problems: Vec<Diagnostic>,
}

impl<'p> DeferredTemporaries<'p> {
    pub fn new(program: &'p TypedProgram) -> Self {
        Self {
            program,
            definitions: OnceCell::new(),
            deferred: FxHashMap::default(),
            problems: Vec::new(),
        }
    }

    pub fn check(mut self) -> Diagnostics {
        for definition in ProgramDefinitions::new(self.program).judged_of_user() {
            self.walk(&definition.value);
        }
        self.problems.into_iter().collect()
    }

    fn walk(&mut self, expr: &'p TypedExpr) {
        if let Some(call) = PassedCall::of(expr) {
            self.check_call(expr, &call);
        }
        for child in expr.children() {
            self.walk(child);
        }
    }

    fn check_call(&mut self, expr: &TypedExpr, call: &PassedCall<'p>) {
        let deferred = self.deferred_lent_arguments(call);
        if !deferred.is_empty() && self.program.type_holds_borrow(&expr.ty) {
            for argument in deferred {
                self.report(call.callee, argument);
            }
        }
    }

    fn deferred_lent_arguments(&mut self, call: &PassedCall<'p>) -> Vec<&'p TypedArgument> {
        let lent = TiedLoans::positions(self.program, call);
        if lent.is_empty() {
            return Vec::new();
        }
        let deferred = self
            .callee_template(call.callee)
            .map(|template| self.deferred_arguments(template))
            .unwrap_or_default();
        lent.into_iter()
            .filter(|position| deferred.defers(*position))
            .map(|position| &call.arguments[position])
            .collect()
    }

    fn deferred_arguments(&mut self, template: &RustTemplate) -> DeferredArguments {
        self.deferred
            .entry(std::ptr::from_ref(template))
            .or_insert_with(|| DeferredArguments::of(template))
            .clone()
    }

    fn callee_template(&self, callee: &'p TypedExpr) -> Option<&'p RustTemplate> {
        self.definitions
            .get_or_init(|| DefinitionTable::of(self.program))
            .called_template(callee)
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
            TypedExprKind::Leaf(TypedLeaf::Global(binding, _)) => {
                Some(self.program.bindings.get(binding).name())
            }
            _ => None,
        }
    }
}
