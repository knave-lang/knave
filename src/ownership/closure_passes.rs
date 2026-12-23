use rustc_hash::{FxHashMap, FxHashSet};

use crate::core::{BindingId, PassedArguments};
use crate::types::{TemplateBorrows, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub(super) struct ClosurePasses<'a> {
    templates: &'a TemplateBorrows,
    borrowed_parameters: &'a FxHashMap<BindingId, FxHashSet<BindingId>>,
    parameters: FxHashMap<BindingId, Vec<BindingId>>,
}

impl<'a> ClosurePasses<'a> {
    pub(super) fn new(program: &'a TypedProgram) -> Self {
        Self {
            templates: &program.template_borrows,
            borrowed_parameters: &program.ownership.borrowing_lambdas,
            parameters: FxHashMap::default(),
        }
    }

    pub(super) fn record(&mut self, closure: BindingId, value: &TypedExpr) {
        if let Some(lambda) = value.lambda_value() {
            let parameters = lambda.params.iter().map(|parameter| parameter.binding);
            self.parameters.insert(closure, parameters.collect());
        }
    }

    pub(super) fn may_lend(&self, callee: &TypedExpr, position: usize) -> bool {
        match &callee.kind {
            TypedExprKind::Leaf(TypedLeaf::Local(closure)) => self.borrows(*closure, position),
            _ => self.may_only_be_used(callee, position),
        }
    }

    fn may_only_be_used(&self, callee: &TypedExpr, position: usize) -> bool {
        self.templates.read_template(callee, false, |parsed, _| {
            let operation = parsed.operation();
            !(operation.expression())
                .is_ok_and(|expression| PassedArguments::of(expression).contains(position))
        })
    }

    fn borrows(&self, closure: BindingId, position: usize) -> bool {
        let parameter =
            (self.parameters.get(&closure)).and_then(|parameters| parameters.get(position));
        let borrowed = self.borrowed_parameters.get(&closure);
        parameter
            .zip(borrowed)
            .is_some_and(|(parameter, borrowed)| borrowed.contains(parameter))
    }
}
