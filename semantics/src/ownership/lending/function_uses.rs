use rustc_hash::{FxHashMap, FxHashSet};

use super::parameter_place::ParameterPlace;
use crate::core::BindingId;
use crate::ownership::named_callee::NamedCallee;
use crate::ownership::subtree::Subtree;
use crate::types::{PassedCall, TypedArgument, TypedExpr, TypedExprKind, TypedLeaf, TypedProgram};

pub enum FunctionUse<'p> {
    Called(&'p [TypedArgument]),
    Passed(ParameterPlace, &'p [TypedArgument]),
    Kept,
}

#[derive(Default)]
pub struct FunctionUses<'p> {
    uses: FxHashMap<BindingId, Vec<FunctionUse<'p>>>,
    recorded: FxHashSet<*const TypedExpr>,
}

impl<'p> FunctionUses<'p> {
    pub fn of(program: &'p TypedProgram) -> Self {
        let expressions: Vec<&TypedExpr> = (program.modules.iter())
            .flat_map(|module| &module.definitions)
            .flat_map(|definition| Subtree::of(&definition.value))
            .collect();
        let mut uses = Self::default();
        (expressions.iter())
            .filter_map(|expr| PassedCall::of(expr))
            .for_each(|call| uses.record_call(call));
        (expressions.into_iter()).for_each(|expr| uses.record(expr, FunctionUse::Kept));
        uses
    }

    pub fn of_function(&self, function: BindingId) -> &[FunctionUse<'p>] {
        self.uses.get(&function).map_or(&[], Vec::as_slice)
    }

    fn record_call(&mut self, call: PassedCall<'p>) {
        self.record(call.callee, FunctionUse::Called(call.arguments));
        let Some(function) = NamedCallee::of(call.callee) else {
            return;
        };
        for (position, argument) in call.arguments.iter().enumerate() {
            let taker = ParameterPlace { function, position };
            self.record(&argument.value, FunctionUse::Passed(taker, call.arguments));
        }
    }

    fn record(&mut self, expr: &'p TypedExpr, function_use: FunctionUse<'p>) {
        if let TypedExprKind::Leaf(TypedLeaf::Local(local)) = expr.kind
            && self.recorded.insert(std::ptr::from_ref(expr))
        {
            self.uses.entry(local).or_default().push(function_use);
        }
    }
}
